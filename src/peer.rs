//! A peer: the document, the iroh endpoint that shares it, and its links to the other peers it knows about.

use std::collections::HashMap;
use std::ffi::c_void;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use iroh::endpoint::{Connection, IdleTimeout, QuicTransportConfig, VarInt, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, Watcher};
use loro::LoroDoc;
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::document::Replica;
use crate::link;

/// The protocol peers speak, which an endpoint accepts and no other.
pub(crate) const ALPN: &[u8] = b"nitro-ui-loro-iroh/1";

/// How often a link that has nothing to send pings, and how long one that hears nothing lives. Short, so that a phone
/// put into airplane mode shows as gone within seconds, and its edits merge as soon as a new link comes up.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(1);
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long closing waits for the runtime's tasks to stop.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(1);

/// The code a link is closed with when the two peers already have another.
const DUPLICATE_LINK: VarInt = VarInt::from_u32(1);
/// The code links are closed with when the peer goes offline.
const OFFLINE: VarInt = VarInt::from_u32(2);

/// The most a TXT record's value may hold, less `addrs=`.
const MAX_ADVERTISED_LENGTH: usize = 249;

/// What a listener hears about.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoroIrohEvent {
    /// Another peer's edits changed the document.
    Document = 0,
    /// A link to another peer came up or went down.
    Links = 1,
    /// The endpoint's addresses changed, so what's advertised should change too.
    Addresses = 2,
}

/// Called from the peer's own threads, never from the one that created it.
pub type LoroIrohListener = unsafe extern "C" fn(context: *mut c_void, event: LoroIrohEvent);

/// A C callback and the context it's called with.
pub(crate) struct Listener {
    callback: LoroIrohListener,
    context: *mut c_void,
}

// SAFETY: whoever creates a peer promises that its listener may be called with its context from any thread, until the
// peer is destroyed.
unsafe impl Send for Listener {}
// SAFETY: as above, from several threads at once too.
unsafe impl Sync for Listener {}

impl Listener {
    /// # Safety
    ///
    /// `callback` must be safe to call with `context` from any thread, at once from several, until the peer that
    /// holds this listener is closed.
    pub(crate) unsafe fn new(callback: LoroIrohListener, context: *mut c_void) -> Self {
        Self { callback, context }
    }

    fn tell(&self, event: LoroIrohEvent) {
        // SAFETY: `new`'s caller promised the callback may be called with the context from any thread.
        unsafe { (self.callback)(self.context, event) };
    }
}

/// What the peer's tasks share.
pub(crate) struct Shared {
    /// The network's replica, which links merge remote edits into and send from.
    pub(crate) doc: LoroDoc,
    pub(crate) endpoint: Endpoint,
    /// Counts the document's changes, local and remote, so that each link wakes to send what its peer lacks.
    pub(crate) changes: watch::Sender<u64>,
    /// Counts links coming and going, so that a dialer knows when to dial again.
    pub(crate) links_changed: watch::Sender<u64>,
    /// Whether the peer may link at all: off, it neither dials nor accepts, as if the phone were in airplane mode.
    pub(crate) online: watch::Sender<bool>,
    links: Mutex<HashMap<EndpointId, Link>>,
    listener: Listener,
}

/// A live connection to another peer, and which of the two dialed it.
struct Link {
    connection: Connection,
    dialer: EndpointId,
}

impl Shared {
    /// Wakes every link, after the document gained ops.
    pub(crate) fn changed(&self) {
        self.changes.send_modify(|count| *count = count.wrapping_add(1));
    }

    /// Merges the UI's own edits, which the UI doesn't need to hear about again.
    fn merge_local(&self, update: &[u8]) {
        if self.doc.import(update).is_ok() {
            self.changed();
        }
    }

    /// Imports updates from another peer, and tells the listener if they changed anything.
    pub(crate) fn import(&self, updates: &[u8]) -> io::Result<()> {
        if updates.is_empty() {
            return Ok(());
        }
        let before = self.doc.oplog_vv();
        self.doc
            .import(updates)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if self.doc.oplog_vv() == before {
            return Ok(());
        }
        self.changed();
        self.listener.tell(LoroIrohEvent::Document);
        Ok(())
    }

    pub(crate) fn is_linked(&self, remote: EndpointId) -> bool {
        lock(&self.links).contains_key(&remote)
    }

    /// Takes a new connection to `remote` as its link, unless it already has one that wins. Two peers that dial each
    /// other at once keep the connection the lower id dialed, so both ends agree on which one goes.
    pub(crate) fn register(&self, remote: EndpointId, connection: &Connection, dialer: EndpointId) -> bool {
        let mut links = lock(&self.links);
        // Read under the lock that going offline takes too, so a link can't slip in as the others close.
        if !*self.online.borrow() {
            return false;
        }
        if let Some(existing) = links.get(&remote) {
            let preferred = self.endpoint.id().min(remote);
            if existing.dialer == preferred && dialer != preferred {
                return false;
            }
            existing.connection.close(DUPLICATE_LINK, b"duplicate");
        }
        links.insert(
            remote,
            Link {
                connection: connection.clone(),
                dialer,
            },
        );
        drop(links);
        self.links_changed();
        true
    }

    /// Forgets the link to `remote`, if it's still `connection`.
    pub(crate) fn unregister(&self, remote: EndpointId, connection: &Connection) {
        let mut links = lock(&self.links);
        if links
            .get(&remote)
            .is_none_or(|link| link.connection.stable_id() != connection.stable_id())
        {
            return;
        }
        links.remove(&remote);
        drop(links);
        self.links_changed();
    }

    /// Lets the peer link, or closes every link and keeps it from linking until it's online again.
    pub(crate) fn set_online(&self, is_online: bool) {
        let links = lock(&self.links);
        self.online.send_replace(is_online);
        if is_online {
            return;
        }
        for link in links.values() {
            link.connection.close(OFFLINE, b"offline");
        }
    }

    fn links_changed(&self) {
        self.links_changed.send_modify(|count| *count = count.wrapping_add(1));
        self.listener.tell(LoroIrohEvent::Links);
    }
}

/// Locks a mutex, carrying on if a thread panicked while holding it: nothing here is left half-changed by a panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
