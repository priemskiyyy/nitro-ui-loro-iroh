//! The C ABI's contract, tested only through the functions Swift and Kotlin call. Peers find each other on the
//! loopback interface here, as service discovery would tell them on a network.

use std::ffi::c_void;
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use loro_iroh_core::{
    LoroIrohEvent, LoroIrohPeer, LoroIrohString, loro_iroh_peer_add_entry, loro_iroh_peer_add_remote,
    loro_iroh_peer_create, loro_iroh_peer_delete_entry, loro_iroh_peer_destroy, loro_iroh_peer_id,
    loro_iroh_peer_link_count, loro_iroh_peer_network_changed, loro_iroh_peer_port, loro_iroh_peer_pull,
    loro_iroh_peer_set_entry, loro_iroh_peer_set_online, loro_iroh_peer_splice_text, loro_iroh_string_free,
};
use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(10);

/// The containers these tests use, as an app would name them: a text and a map.
const NOTE: &str = "note";
/// The room these tests' peers are in, unless a test is about rooms.
const ROOM: &str = "contract";
const CARDS: &str = "cards";

/// A peer that destroys itself, so that a failing assertion doesn't leave its endpoint open.
struct Peer(*mut LoroIrohPeer);

impl Peer {
    /// A peer in the room every test shares, with nothing saved: tests link their peers by hand, so other tests'
    /// peers never find them.
    fn new() -> Self {
        Self::open(ROOM, "").expect("the endpoint bound")
    }

    /// A peer in `room` that saves its document at `path`, or nowhere if it's empty.
    fn open(room: &str, path: &str) -> Option<Self> {
        // SAFETY: each pointer and length describe a string, and the listener ignores its context and is safe to
        // call from any thread.
        let pointer = unsafe {
            loro_iroh_peer_create(
                room.as_ptr(),
                room.len(),
                path.as_ptr(),
                path.len(),
                Some(ignore),
                ptr::null_mut(),
            )
        };
        (!pointer.is_null()).then(|| Self(pointer))
    }

    /// A peer like `new`'s that counts the document events it hears in `documents`, which must outlive it.
    fn counting(documents: &AtomicUsize) -> Self {
        // SAFETY: the room's pointer and length describe a string, and the listener is safe to call from any thread
        // with a counter that outlives the peer.
        let pointer = unsafe {
            loro_iroh_peer_create(
                ROOM.as_ptr(),
                ROOM.len(),
                ptr::null(),
                0,
                Some(count_documents),
                ptr::from_ref(documents).cast_mut().cast(),
            )
        };
        assert!(!pointer.is_null(), "the endpoint bound");
        Self(pointer)
    }

    fn id(&self) -> String {
        // SAFETY: the peer is live.
        take(unsafe { loro_iroh_peer_id(self.0) })
    }

    fn port(&self) -> u16 {
        // SAFETY: the peer is live.
        unsafe { loro_iroh_peer_port(self.0) }
    }

    fn add_remote(&self, id: &str, addresses: &str) -> bool {
        // SAFETY: the peer is live, and each pointer and length describe a string.
        unsafe { loro_iroh_peer_add_remote(self.0, id.as_ptr(), id.len(), addresses.as_ptr(), addresses.len()) }
    }

    /// Tells this peer where `other` listens, on the loopback interface.
    fn hear_of(&self, other: &Peer) {
        assert!(self.add_remote(&other.id(), &format!("127.0.0.1:{}", other.port())));
    }

    fn link_count(&self) -> usize {
        // SAFETY: the peer is live.
        unsafe { loro_iroh_peer_link_count(self.0) }
    }

    fn splice(&self, index: usize, delete_count: usize, text: &str) -> bool {
        self.splice_text(NOTE, index, delete_count, text)
    }

    fn splice_text(&self, name: &str, index: usize, delete_count: usize, text: &str) -> bool {
        // SAFETY: the peer is live, and each pointer and length describe a string.
        unsafe {
            loro_iroh_peer_splice_text(
                self.0,
                name.as_ptr(),
                name.len(),
                index,
                delete_count,
                text.as_ptr(),
                text.len(),
            )
        }
    }

    fn pull(&self) -> Value {
        // SAFETY: the peer is live.
        serde_json::from_str(&take(unsafe { loro_iroh_peer_pull(self.0) })).unwrap()
    }

    fn text(&self, name: &str) -> String {
        self.pull()["values"][name].as_str().unwrap_or_default().to_owned()
    }

    fn note(&self) -> String {
        self.text(NOTE)
    }

    fn set_online(&self, is_online: bool) {
        // SAFETY: the peer is live.
        unsafe { loro_iroh_peer_set_online(self.0, is_online) };
    }

    fn add_entry(&self, value: &str) -> String {
        // SAFETY: the peer is live, and each pointer and length describe a string.
        take(unsafe { loro_iroh_peer_add_entry(self.0, CARDS.as_ptr(), CARDS.len(), value.as_ptr(), value.len()) })
    }

    fn set_entry(&self, key: &str, value: &str) -> bool {
        // SAFETY: the peer is live, and each pointer and length describe a string.
        unsafe {
            loro_iroh_peer_set_entry(
                self.0,
                CARDS.as_ptr(),
                CARDS.len(),
                key.as_ptr(),
                key.len(),
                value.as_ptr(),
                value.len(),
            )
        }
    }

    fn delete_entry(&self, key: &str) -> bool {
        // SAFETY: the peer is live, and each pointer and length describe a string.
        unsafe { loro_iroh_peer_delete_entry(self.0, CARDS.as_ptr(), CARDS.len(), key.as_ptr(), key.len()) }
    }

    fn cards(&self) -> Value {
        let cards = self.pull()["values"][CARDS].clone();
        if cards.is_null() { json!({}) } else { cards }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        // SAFETY: the peer is live, and dropping is its last use.
        unsafe { loro_iroh_peer_destroy(self.0) };
    }
}

unsafe extern "C" fn ignore(_context: *mut c_void, _event: LoroIrohEvent) {}

unsafe extern "C" fn count_documents(context: *mut c_void, event: LoroIrohEvent) {
    if event != LoroIrohEvent::Document {
        return;
    }
    // SAFETY: `Peer::counting`'s caller keeps the counter alive until the peer is destroyed.
    unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::SeqCst);
}

fn take(string: LoroIrohString) -> String {
    let text = if string.data.is_null() {
        String::new()
    } else {
        // SAFETY: the string's pointer and length describe bytes Rust allocated.
        String::from_utf8(unsafe { slice::from_raw_parts(string.data, string.length) }.to_vec()).unwrap()
    };
    // SAFETY: the string came from the peer and is freed once.
    unsafe { loro_iroh_string_free(string) };
    text
}

/// Waits until `condition` holds, and says how long that took.
fn wait_until(what: &str, condition: impl Fn() -> bool) -> Duration {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < PATIENCE, "{what} within {PATIENCE:?}");
        std::thread::sleep(Duration::from_micros(100));
    }
    start.elapsed()
}

/// Pulls until the note reads `text`, and returns every splice the pulls on the way gave.
fn wait_until_pulled(peer: &Peer, text: &str) -> Value {
    let start = Instant::now();
    let mut splices = Vec::new();
    loop {
        let pulled = peer.pull();
        if let Some(pulled_splices) = pulled["splices"][NOTE].as_array() {
            splices.extend(pulled_splices.iter().cloned());
        }
        if pulled["values"][NOTE] == text {
            return Value::Array(splices);
        }
        assert!(
            start.elapsed() < PATIENCE,
            "the note reads {text:?} within {PATIENCE:?}"
        );
        std::thread::sleep(Duration::from_micros(100));
    }
}

fn linked_pair() -> (Peer, Peer) {
    let first = Peer::new();
    let second = Peer::new();
    first.hear_of(&second);
    second.hear_of(&first);
    wait_until("both peers link", || {
        first.link_count() == 1 && second.link_count() == 1
    });
    (first, second)
}

#[test]
fn an_edit_on_either_peer_reaches_the_other() {
    let (first, second) = linked_pair();

    assert!(first.splice(0, 0, "Hello"));
    wait_until("the first peer's edit arrives", || second.note() == "Hello");
    assert!(second.splice(5, 0, ", world"));
    wait_until("the second peer's edit arrives", || first.note() == "Hello, world");
}

#[test]
fn a_pull_says_where_each_remote_edit_landed_in_utf16_code_units() {
    let (first, second) = linked_pair();
    assert!(first.splice(0, 0, "a👋b"));
    wait_until_pulled(&second, "a👋b");

    // The wave is two code units, so `b` is at 3.
    assert!(first.splice(3, 1, "cd"));
    let splices = wait_until_pulled(&second, "a👋cd");
    assert_eq!(
        splices,
        json!([
            { "index": 3, "deleteCount": 1, "text": "" },
            { "index": 3, "deleteCount": 0, "text": "cd" },
        ])
    );
}

#[test]
fn splices_from_several_edits_apply_in_order_to_give_the_new_text() {
    let (first, second) = linked_pair();
    assert!(first.splice(0, 0, "a👋b"));
    wait_until_pulled(&second, "a👋b");

    second.set_online(false);
    wait_until("the link goes", || first.link_count() == 0);
    assert!(first.splice(3, 1, "cd"));
    assert!(first.splice(0, 0, "X🦀"));
    assert!(first.splice(8, 0, "!"));
    second.set_online(true);
    let splices = wait_until_pulled(&second, "X🦀a👋cd!");

    let mut text: Vec<u16> = "a👋b".encode_utf16().collect();
    for splice in splices.as_array().unwrap() {
        let index = usize::try_from(splice["index"].as_u64().unwrap()).unwrap();
        let delete_count = usize::try_from(splice["deleteCount"].as_u64().unwrap()).unwrap();
        let inserted: Vec<u16> = splice["text"].as_str().unwrap().encode_utf16().collect();
        text.splice(index..index + delete_count, inserted);
    }
    assert_eq!(String::from_utf16(&text).unwrap(), "X🦀a👋cd!");
}

#[test]
fn remote_edits_wake_the_ui_once_until_it_pulls_them() {
    // Declared first, so it outlives the peer that counts into it.
    let documents = AtomicUsize::new(0);
    let first = Peer::new();
    let second = Peer::counting(&documents);
    first.hear_of(&second);
    second.hear_of(&first);
    wait_until("the peers link", || first.link_count() == 1 && second.link_count() == 1);

    // Apart in time, so that each goes out in a frame of its own.
    for (index, letter) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        assert!(first.splice(index, 0, letter));
        std::thread::sleep(Duration::from_millis(50));
    }
    wait_until("the first edit arrives", || documents.load(Ordering::SeqCst) > 0);
    std::thread::sleep(Duration::from_millis(300));

    assert_eq!(documents.load(Ordering::SeqCst), 1);
    assert_eq!(second.note(), "abcde");
    assert!(first.splice(5, 0, "f"));
    wait_until("an edit after the pull wakes it again", || {
        documents.load(Ordering::SeqCst) == 2
    });
}

#[test]
fn a_pull_with_nothing_new_has_no_splices() {
    let (first, second) = linked_pair();
    assert!(first.splice(0, 0, "Hi"));
    wait_until_pulled(&second, "Hi");

    assert_eq!(second.pull()["splices"], json!({}));
    assert_eq!(
        first.pull()["splices"],
        json!({}),
        "a phone's own edits aren't splices it has to apply"
    );
}

#[test]
fn an_entry_added_on_one_peer_arrives_as_the_same_json_on_the_other() {
    let (first, second) = linked_pair();

    let key = first.add_entry(r#"{"x":0.25,"y":0.5,"z":1,"label":"🌵","tags":["green"]}"#);
    wait_until("the entry arrives", || second.cards().get(&key).is_some());
    assert_eq!(
        second.cards()[&key],
        json!({ "x": 0.25, "y": 0.5, "z": 1, "label": "🌵", "tags": ["green"] })
    );
}

#[test]
fn entry_keys_are_unique_across_peers() {
    let (first, second) = linked_pair();

    let keys = [first.add_entry("1"), second.add_entry("2"), first.add_entry("3")];
    wait_until("every entry reaches both", || {
        first.cards().as_object().unwrap().len() == 3 && second.cards().as_object().unwrap().len() == 3
    });
    assert_ne!(keys[0], keys[1]);
    assert_ne!(keys[0], keys[2]);
}

#[test]
fn a_set_entry_moves_on_the_other_peer() {
    let (first, second) = linked_pair();
    let key = first.add_entry(r#"{"x":0.1,"y":0.1}"#);
    wait_until("the entry arrives", || second.cards().get(&key).is_some());

    assert!(second.set_entry(&key, r#"{"x":0.75,"y":0.5}"#));
    wait_until("the move arrives", || {
        first.cards()[&key] == json!({ "x": 0.75, "y": 0.5 })
    });
}

#[test]
fn setting_an_entry_drops_the_fields_it_no_longer_has() {
    let peer = Peer::new();
    let key = peer.add_entry(r#"{"x":1,"label":"🌵"}"#);

    assert!(peer.set_entry(&key, r#"{"x":2}"#));
    assert_eq!(peer.cards()[&key], json!({ "x": 2 }));
}

#[test]
fn changing_different_fields_of_an_entry_while_apart_keeps_both_changes() {
    let (first, second) = linked_pair();
    let key = first.add_entry(r#"{"x":0,"y":0,"label":"🌵"}"#);
    wait_until("the entry arrives", || second.cards().get(&key).is_some());

    first.set_online(false);
    wait_until("the link goes", || second.link_count() == 0);
    assert!(first.set_entry(&key, r#"{"x":0,"y":0,"label":"🍋"}"#));
    assert!(second.set_entry(&key, r#"{"x":0.5,"y":0.5,"label":"🌵"}"#));
    first.set_online(true);

    let merged = json!({ "x": 0.5, "y": 0.5, "label": "🍋" });
    wait_until("both boards merge", || {
        first.cards()[&key] == merged && second.cards()[&key] == merged
    });
}

#[test]
fn a_deleted_entry_goes_from_both_peers() {
    let (first, second) = linked_pair();
    let key = first.add_entry(r#"{"label":"🌵"}"#);
    wait_until("the entry arrives", || second.cards().get(&key).is_some());

    assert!(second.delete_entry(&key));
    wait_until("the deletion arrives", || first.cards().get(&key).is_none());
}

#[test]
fn an_entry_that_does_not_exist_cannot_be_deleted() {
    let peer = Peer::new();

    assert!(!peer.delete_entry("nothing"));
    assert_eq!(peer.cards(), json!({}));
}

#[test]
fn a_value_that_is_not_json_is_refused() {
    let peer = Peer::new();

    assert_eq!(peer.add_entry("{"), "");
    assert!(!peer.set_entry("key", "not json"));
    assert_eq!(peer.cards(), json!({}));
}

#[test]
fn texts_with_different_names_are_edited_and_spliced_apart() {
    let (first, second) = linked_pair();

    assert!(first.splice_text("title", 0, 0, "Groceries"));
    assert!(first.splice_text(NOTE, 0, 0, "milk"));
    wait_until("both texts arrive", || {
        second.text("title") == "Groceries" && second.note() == "milk"
    });
    assert!(first.splice_text("title", 0, 0, "🛒 "));
    let pulled = loop {
        let pulled = second.pull();
        if pulled["values"]["title"] == "🛒 Groceries" {
            break pulled;
        }
    };
    assert_eq!(
        pulled["splices"],
        json!({ "title": [{ "index": 0, "deleteCount": 0, "text": "🛒 " }] })
    );
    assert_eq!(pulled["values"][NOTE], "milk");
}

#[test]
fn a_peer_told_the_network_changed_keeps_its_links_and_syncs() {
    let (first, second) = linked_pair();

    // SAFETY: the peer is live.
    unsafe { loro_iroh_peer_network_changed(first.0) };
    assert!(first.splice(0, 0, "still here"));
    wait_until("the edit arrives", || second.note() == "still here");
}

#[test]
fn edits_made_while_offline_merge_with_none_lost_and_none_twice() {
    let (first, second) = linked_pair();
    assert!(first.splice(0, 0, "base"));
    let card = first.add_entry(r#"{"x":0,"y":0,"label":"🌵"}"#);
    wait_until_pulled(&second, "base");
    wait_until("the card arrives", || second.cards().get(&card).is_some());

    first.set_online(false);
    wait_until("both see the link go", || {
        first.link_count() == 0 && second.link_count() == 0
    });
    assert!(first.splice(4, 0, " first"));
    assert_ne!(first.add_entry(r#"{"x":0.5,"y":0.5,"label":"🍋"}"#), "");
    assert!(second.splice(0, 0, "second "));
    assert!(second.set_entry(&card, r#"{"x":0.4,"y":0.5,"label":"🌵"}"#));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(second.note(), "second base", "nothing crosses while offline");

    first.set_online(true);
    wait_until("both link again", || {
        first.link_count() == 1 && second.link_count() == 1
    });
    wait_until("both notes merge", || {
        first.note() == "second base first" && second.note() == first.note()
    });
    wait_until("both boards merge", || first.cards() == second.cards());
    let cards = first.cards();
    assert_eq!(cards.as_object().unwrap().len(), 2);
    assert_eq!(cards[&card]["x"], 0.4);
}

#[test]
fn typing_at_the_same_place_while_apart_keeps_both_words() {
    let (first, second) = linked_pair();
    assert!(first.splice(0, 0, "[]"));
    wait_until_pulled(&second, "[]");

    first.set_online(false);
    wait_until("the link goes", || second.link_count() == 0);
    assert!(first.splice(1, 0, "cat"));
    assert!(second.splice(1, 0, "dog"));
    first.set_online(true);

    wait_until("both notes merge", || {
        first.note() == second.note() && first.note().len() == 8
    });
    let note = first.note();
    assert!(
        note == "[catdog]" || note == "[dogcat]",
        "each word once, neither split: {note}"
    );
}

#[test]
fn a_peer_that_only_one_side_heard_of_still_links() {
    let first = Peer::new();
    let second = Peer::new();
    second.hear_of(&first);
    first.hear_of(&second);
    let third = Peer::new();
    third.hear_of(&first);

    wait_until("the third peer links to the first", || third.link_count() == 1);
    assert!(third.splice(0, 0, "Hi"));
    wait_until("the edit reaches the first peer", || first.note() == "Hi");
    wait_until("and through it the second", || second.note() == "Hi");
}

#[test]
fn a_remote_that_does_not_parse_is_refused() {
    let peer = Peer::new();
    let other = Peer::new();
    let id = other.id();

    assert!(!peer.add_remote("not an id", "127.0.0.1:1"));
    assert!(!peer.add_remote(&id, ""));
    assert!(!peer.add_remote(&id, "127.0.0.1"));
    assert!(!peer.add_remote(&id, &vec!["127.0.0.1:1"; 17].join(",")));
    assert!(peer.add_remote(&id, &vec!["127.0.0.1:1"; 16].join(",")));
}

#[test]
fn a_peer_told_about_itself_does_not_link_to_itself() {
    let peer = Peer::new();

    peer.hear_of(&peer);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(peer.link_count(), 0);
}

#[test]
fn positions_count_utf16_code_units() {
    let peer = Peer::new();

    assert!(peer.splice(0, 0, "a👋b"));
    // The wave is two code units, so `b` is at 3.
    assert!(peer.splice(3, 1, "c"));
    assert_eq!(peer.note(), "a👋c");
    assert!(!peer.splice(2, 1, "x"), "half a wave can't be deleted");
    assert!(!peer.splice(5, 0, "x"), "nothing past the end");
    assert_eq!(peer.note(), "a👋c");
}

#[test]
#[ignore = "a measurement, not a check: cargo test --release -- --ignored --nocapture"]
fn an_edit_crosses_loopback_in_well_under_a_millisecond() {
    let (first, second) = linked_pair();
    let mut times: Vec<Duration> = (0..200)
        .map(|count| {
            let text = format!("{count} ");
            let expected = first.note() + &text;
            assert!(first.splice(first.note().encode_utf16().count(), 0, &text));
            wait_until("the edit arrives", || second.note() == expected)
        })
        .collect();
    times.sort();
    println!(
        "edit to arrival over loopback: median {:?}, 95th percentile {:?}",
        times[times.len() / 2],
        times[times.len() * 95 / 100]
    );
}

/// A file in a folder of the test's own, which the folder's removal cleans up.
struct SavedDocument {
    folder: std::path::PathBuf,
}

impl SavedDocument {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("loro-iroh-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self { folder }
    }

    fn path(&self) -> String {
        self.folder.join("document.loro").to_str().unwrap().to_owned()
    }
}

impl Drop for SavedDocument {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn peers_in_different_rooms_do_not_link() {
    let first = Peer::open("kitchen", "").unwrap();
    let second = Peer::open("garden", "").unwrap();
    first.hear_of(&second);
    second.hear_of(&first);

    std::thread::sleep(Duration::from_secs(3));

    assert_eq!(first.link_count(), 0);
    assert_eq!(second.link_count(), 0);
}

#[test]
fn a_room_name_that_is_not_letters_digits_and_dashes_is_refused() {
    assert!(Peer::open("", "").is_none());
    assert!(Peer::open("two words", "").is_none());
    assert!(Peer::open("slash/ed", "").is_none());
    assert!(Peer::open(&"a".repeat(64), "").is_none());
    assert!(Peer::open(&"a".repeat(63), "").is_some());
}

#[test]
fn a_peer_starts_with_what_the_last_one_saved_at_its_path() {
    let saved = SavedDocument::new("closed");
    let first = Peer::open(ROOM, &saved.path()).unwrap();
    assert!(first.splice(0, 0, "kept 🌵"));
    drop(first);

    let second = Peer::open(ROOM, &saved.path()).unwrap();

    assert_eq!(second.note(), "kept 🌵");
}

#[test]
fn a_peer_saves_while_it_runs_so_an_app_that_is_killed_keeps_its_edits() {
    let saved = SavedDocument::new("running");
    let first = Peer::open(ROOM, &saved.path()).unwrap();
    assert!(first.splice(0, 0, "kept"));

    wait_until("the edit is saved", || {
        Peer::open(ROOM, &saved.path()).is_some_and(|second| second.note() == "kept")
    });
}

#[test]
fn a_peer_whose_saved_document_does_not_parse_starts_empty() {
    let saved = SavedDocument::new("broken");
    std::fs::write(saved.path(), b"not a loro document").unwrap();

    let peer = Peer::open(ROOM, &saved.path()).unwrap();

    assert_eq!(peer.note(), "");
}

#[test]
#[ignore = "a measurement, not a check: cargo test --release -- --ignored --nocapture"]
fn a_minute_of_dragging_saves_in_well_under_a_hundred_kilobytes() {
    let saved = SavedDocument::new("dragging");
    let peer = Peer::open(ROOM, &saved.path()).unwrap();
    let key = peer.add_entry(r#"{"x":0.5,"y":0.5,"z":1,"label":"🌵","hue":120}"#);
    // A move for each frame of a minute at 60 Hz, as a drag writes them. Loro keeps every one.
    for step in 0..3600_u16 {
        let shift = f64::from(step) / 10_000.0;
        let card = json!({ "x": 0.1 + shift, "y": 0.9 - shift, "z": 1, "label": "🌵", "hue": 120 });
        assert!(peer.set_entry(&key, &card.to_string()));
    }
    drop(peer);
    let bytes = std::fs::metadata(saved.path()).unwrap().len();
    println!("a minute of dragging a card, saved: {} KB", bytes / 1000);
    assert!(bytes < 100_000);
}
