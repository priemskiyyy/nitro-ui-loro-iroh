//! The replica the UI edits and reads. It changes only on the thread that calls in, so every index the UI gives
//! matches the text it shows, however many remote edits are on their way. Remote edits reach it when the UI pulls
//! them from the network's replica, and texts' changes come out as UTF-16 splices the UI applies to its text fields,
//! moving the cursor along with them.
//!
//! The document is whatever root containers the UI names: texts, and maps whose entries are JSON values. An object
//! entry is a map of its own, so two phones changing different fields of it at once both keep their change.

use std::collections::HashMap;
use std::mem;
use std::sync::{Arc, Mutex, PoisonError};

use loro::event::Diff;
use loro::{
    Container, ContainerID, ContainerType, ExportMode, LoroDoc, LoroError, LoroMap, LoroValue, Subscription, TextDelta,
    ToJson, ValueOrContainer,
};
use serde_json::{Map, Value, json};

/// One root text's change: its name, and deltas against the text the change before it left.
type TextChange = (String, Vec<TextDelta>);

pub(crate) struct Replica {
    doc: LoroDoc,
    /// Root texts' changes from imports since the last pull, in the order Loro reported them.
    deltas: Arc<Mutex<Vec<TextChange>>>,
    /// How many entries this replica has added, which makes the next one's key.
    added_entries: u64,
    _imports: Subscription,
    _local_updates: Subscription,
}

impl Replica {
    /// A replica that hands each local edit, encoded, to `on_local_update`.
    pub(crate) fn new(on_local_update: impl Fn(Vec<u8>) + Send + Sync + 'static) -> Self {
        let doc = LoroDoc::new();
        let deltas = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&deltas);
        let imports = doc.subscribe_root(Arc::new(move |event| {
            if !event.triggered_by.is_import() {
                return;
            }
            let mut collected = collected.lock().unwrap_or_else(PoisonError::into_inner);
            for change in event.events {
                let ContainerID::Root {
                    name,
                    container_type: ContainerType::Text,
                } = change.target
                else {
                    continue;
                };
                if let Diff::Text(deltas) = change.diff {
                    collected.push((name.to_string(), deltas));
                }
            }
        }));
        let local_updates = doc.subscribe_local_update(Box::new(move |update| {
            on_local_update(update.clone());
            true
        }));
        Self {
            doc,
            deltas,
            added_entries: 0,
            _imports: imports,
            _local_updates: local_updates,
        }
    }

    /// Deletes `delete_count` UTF-16 code units of the text `name` at `index` and inserts `text` there. Returns false,
    /// changing nothing, if the range is past the end or splits a character.
    pub(crate) fn splice_text(&self, name: &str, index: usize, delete_count: usize, text: &str) -> bool {
        if self.doc.get_text(name).splice_utf16(index, delete_count, text).is_err() {
            return false;
        }
        self.doc.commit();
        true
    }

    /// Adds `value` to the map `name` under a new key, and returns the key. Keys start with the replica's Loro peer
    /// id, so two phones never make the same one.
    pub(crate) fn add_entry(&mut self, name: &str, value: Value) -> Result<String, LoroError> {
        let key = format!("{:016x}-{}", self.doc.peer_id(), self.added_entries);
        self.added_entries += 1;
        self.set_entry(name, &key, value)?;
        Ok(key)
    }

    /// Makes the entry `key` of the map `name` equal `value`. An object writes only the fields that differ, and
    /// deletes the ones it lacks, so that it doesn't undo another phone's change to a field it left alone.
    pub(crate) fn set_entry(&self, name: &str, key: &str, value: Value) -> Result<(), LoroError> {
        let map = self.doc.get_map(name);
        let Value::Object(fields) = value else {
            map.insert(key, LoroValue::from(value))?;
            self.doc.commit();
            return Ok(());
        };
        let entry = match map.get(key) {
            Some(ValueOrContainer::Container(Container::Map(entry))) => entry,
            Some(_) | None => map.insert_container(key, LoroMap::new())?,
        };
        write_fields(&entry, fields)?;
        self.doc.commit();
        Ok(())
    }

    /// Deletes the entry `key` of the map `name`. Returns false if there's no such entry.
    pub(crate) fn delete_entry(&self, name: &str, key: &str) -> bool {
        let map = self.doc.get_map(name);
        if map.get(key).is_none() || map.delete(key).is_err() {
            return false;
        }
        self.doc.commit();
        true
    }

    /// Merges every edit made here into the network's replica now, rather than when the queue of local updates reaches
    /// them, so that a last save has them all.
    pub(crate) fn merge_into(&self, network: &LoroDoc) {
        if let Ok(updates) = self.doc.export(ExportMode::updates(&network.oplog_vv())) {
            let _ = network.import(&updates);
        }
    }

    /// Brings in what the network's replica has that this one lacks, and describes the result as JSON: `values`, every
    /// root container's value by name, and `splices`, for each text that changed, the splices that turned its old text
    /// into the new one. The values come as other phones wrote them, so the UI checks them.
    // ponytail: every pull describes the whole document, which a board and a note keep to kilobytes. A document of
    // megabytes would want only the roots an import touched, from its events' targets.
    pub(crate) fn pull(&self, network: &LoroDoc) -> Result<String, LoroError> {
        if self.doc.oplog_vv().includes_vv(&network.oplog_vv()) {
            let pulled = json!({ "values": self.doc.get_deep_value().to_json_value(), "splices": {} });
            return Ok(pulled.to_string());
        }
        let before = self.doc.get_deep_value();
        let updates = network
            .export(ExportMode::updates(&self.doc.oplog_vv()))
            .map_err(|error| LoroError::DecodeError(error.to_string().into()))?;
        self.doc.import(&updates)?;
        let deltas = mem::take(&mut *self.deltas.lock().unwrap_or_else(PoisonError::into_inner));
        let pulled = json!({
            "values": self.doc.get_deep_value().to_json_value(),
            "splices": splices_by_text(&before, deltas),
        });
        Ok(pulled.to_string())
    }
}

fn write_fields(entry: &LoroMap, fields: Map<String, Value>) -> Result<(), LoroError> {
    let mut stale = Vec::new();
    entry.for_each(|field, _| {
        if !fields.contains_key(field) {
            stale.push(field.to_owned());
        }
    });
    for field in stale {
        entry.delete(&field)?;
    }
    for (field, value) in fields {
        let value = LoroValue::from(value);
        if matches!(entry.get(&field), Some(ValueOrContainer::Value(current)) if current == value) {
            continue;
        }
        entry.insert(&field, value)?;
    }
    Ok(())
}

/// Each changed text's splices, by name. A text's old value is what the root held under its name before the import,
/// or nothing if that wasn't a text.
fn splices_by_text(before: &LoroValue, deltas: Vec<TextChange>) -> Map<String, Value> {
    let mut changes: HashMap<String, Vec<Vec<TextDelta>>> = HashMap::new();
    for (name, deltas) in deltas {
        changes.entry(name).or_default().push(deltas);
    }
    changes
        .into_iter()
        .map(|(name, deltas)| {
            let old_text = old_text(before, &name);
            (name, Value::Array(utf16_splices(old_text, &deltas)))
        })
        .collect()
}

fn old_text<'a>(before: &'a LoroValue, name: &str) -> &'a str {
    let LoroValue::Map(roots) = before else {
        return "";
    };
    match roots.get(name) {
        Some(LoroValue::String(text)) => text,
        Some(_) | None => "",
    }
}

/// Turns Loro's deltas, which count Unicode scalar values, into splices that count UTF-16 code units, as text views
/// do. Each splice applies to the text the ones before it left.
fn utf16_splices(old_text: &str, changes: &[Vec<TextDelta>]) -> Vec<Value> {
    let mut text = old_text.to_owned();
    let mut splices = Vec::new();
    for deltas in changes {
        let mut characters = text.chars();
        let mut edited = String::with_capacity(text.len());
        let mut position = 0;
        for delta in deltas {
            match delta {
                TextDelta::Retain { retain, .. } => {
                    for character in characters.by_ref().take(*retain) {
                        edited.push(character);
                        position += character.len_utf16();
                    }
                }
                TextDelta::Insert { insert, .. } => {
                    splices.push(json!({ "index": position, "deleteCount": 0, "text": insert }));
                    edited.push_str(insert);
                    position += insert.encode_utf16().count();
                }
                TextDelta::Delete { delete } => {
                    let count: usize = characters.by_ref().take(*delete).map(char::len_utf16).sum();
                    splices.push(json!({ "index": position, "deleteCount": count, "text": "" }));
                }
            }
        }
        edited.extend(characters);
        text = edited;
    }
    splices
}
