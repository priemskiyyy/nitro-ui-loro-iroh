//! A peer: the document, the iroh endpoint that shares it, and its links to the other peers it knows about.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use iroh::endpoint::{Connection, IdleTimeout, QuicTransportConfig, VarInt, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, Watcher};
use loro::{ExportMode, LoroDoc};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::sleep;

use crate::document::Replica;
use crate::link;

/// The protocol peers speak, before the room's name: an endpoint accepts its own room's and no other.
const ALPN_PREFIX: &str = "nitro-ui-loro-iroh/1/";

/// How often a link that has nothing to send pings, and how long one that hears nothing lives. Short, so that a phone
/// put into airplane mode shows as gone within seconds, and its edits merge as soon as a new link comes up.
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(1);
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long after a change the document is saved, so that a burst of edits, a drag's or a merge's, is written once,
/// and an app that's killed loses at most this much.
const SAVE_DELAY: Duration = Duration::from_millis(500);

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
    /// Another peer's edits changed the document. Told once, the listener isn't told again until the document is
    /// pulled, so a burst of edits costs the UI one pull rather than one for each frame that brought them.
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
    /// The room's protocol, the only one the endpoint accepts and dials with.
    pub(crate) alpn: Vec<u8>,
    /// Counts the document's changes, local and remote, so that each link wakes to send what its peer lacks.
    pub(crate) changes: watch::Sender<u64>,
    /// Counts links coming and going, so that a dialer knows when to dial again.
    pub(crate) links_changed: watch::Sender<u64>,
    /// Whether the peer may link at all: off, it neither dials nor accepts, as if the phone were in airplane mode.
    pub(crate) online: watch::Sender<bool>,
    /// Whether the listener was told of remote edits that haven't been pulled yet.
    is_pull_due: AtomicBool,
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
        if !self.is_pull_due.swap(true, Ordering::SeqCst) {
            self.listener.tell(LoroIrohEvent::Document);
        }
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

/// The document and the endpoint that shares it, on a runtime of their own, so that networking and merging stay off
/// the threads that call in. The UI has a replica of its own, which only it changes.
pub(crate) struct Peer {
    runtime: Runtime,
    shared: Arc<Shared>,
    replica: Mutex<Replica>,
    /// A task for each remote peer, which keeps a link to it up.
    dialers: Mutex<HashMap<EndpointId, Dialer>>,
    /// Where the document is saved, if anywhere.
    path: Option<PathBuf>,
}

struct Dialer {
    address: watch::Sender<EndpointAddr>,
    // Kept so that closing the peer is what stops it, not dropping the map's entry.
    _task: JoinHandle<()>,
}

impl Peer {
    pub(crate) fn new(room: &str, path: Option<PathBuf>, listener: Listener) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("loro-iroh")
            .enable_all()
            .build()?;
        let alpn = format!("{ALPN_PREFIX}{room}").into_bytes();
        let endpoint = runtime.block_on(bind(alpn.clone()))?;
        let doc = LoroDoc::new();
        if let Some(path) = &path {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            // A saved document that doesn't parse is lost already. Starting empty at least opens, and the other
            // phones fill it back in.
            if let Ok(saved) = fs::read(path) {
                let _ = doc.import(&saved);
            }
        }
        let shared = Arc::new(Shared {
            doc,
            endpoint,
            alpn,
            changes: watch::channel(0).0,
            links_changed: watch::channel(0).0,
            online: watch::channel(true).0,
            is_pull_due: AtomicBool::new(false),
            links: Mutex::default(),
            listener,
        });
        let (local_updates, receiver) = mpsc::unbounded_channel();
        let replica = Replica::new(move |update| {
            // The receiver lives as long as the runtime, which outlives the replica.
            let _ = local_updates.send(update);
        });
        runtime.spawn(merge_local_updates(Arc::clone(&shared), receiver));
        runtime.spawn(link::accept(Arc::clone(&shared)));
        runtime.spawn(watch_addresses(Arc::clone(&shared)));
        if let Some(path) = &path {
            // Subscribed here, not in the task: a receiver counts what was sent before it as seen, and an edit made
            // before the task first ran would wait for another to be saved.
            let changes = shared.changes.subscribe();
            runtime.spawn(save_changes(Arc::clone(&shared), path.clone(), changes));
        }
        Ok(Self {
            runtime,
            shared,
            replica: Mutex::new(replica),
            dialers: Mutex::default(),
            path,
        })
    }

    pub(crate) fn id(&self) -> EndpointId {
        self.shared.endpoint.id()
    }

    /// The UI's replica, for an edit or a pull.
    pub(crate) fn replica(&self) -> MutexGuard<'_, Replica> {
        lock(&self.replica)
    }

    /// Brings remote edits into the UI's replica, and describes it as JSON.
    pub(crate) fn pull(&self) -> Result<String, loro::LoroError> {
        // Cleared before the network's replica is read, so that an import this pull misses tells the listener again.
        self.shared.is_pull_due.store(false, Ordering::SeqCst);
        self.replica().pull(&self.shared.doc)
    }

    /// The UDP port the endpoint listens on, over IPv4.
    pub(crate) fn port(&self) -> u16 {
        self.shared
            .endpoint
            .bound_sockets()
            .iter()
            .find(|address| address.is_ipv4())
            .map_or(0, SocketAddr::port)
    }

    /// The addresses others can reach this peer at, comma-separated, IPv4 first, short enough for a TXT record.
    /// Loopback and link-local addresses reach no other phone, so they're left out.
    pub(crate) fn advertised_addresses(&self) -> String {
        let mut addresses: Vec<SocketAddr> = self
            .shared
            .endpoint
            .addr()
            .ip_addrs()
            .copied()
            .filter(is_reachable_from_elsewhere)
            .collect();
        addresses.sort_by_key(SocketAddr::is_ipv6);
        let mut advertised = String::new();
        for address in addresses {
            let entry = address.to_string();
            let separator = usize::from(!advertised.is_empty());
            if advertised.len() + separator + entry.len() > MAX_ADVERTISED_LENGTH {
                break;
            }
            if separator == 1 {
                advertised.push(',');
            }
            advertised.push_str(&entry);
        }
        advertised
    }

    /// Keeps a link to the peer at `address` up from now on. Hearing of a peer again updates where to dial it.
    pub(crate) fn add_remote(&self, address: EndpointAddr) {
        if address.id == self.id() {
            return;
        }
        let mut dialers = lock(&self.dialers);
        if let Some(dialer) = dialers.get(&address.id) {
            dialer.address.send_replace(address);
            return;
        }
        let id = address.id;
        let (sender, receiver) = watch::channel(address);
        let task = self
            .runtime
            .spawn(link::keep_linked(Arc::clone(&self.shared), receiver));
        dialers.insert(
            id,
            Dialer {
                address: sender,
                _task: task,
            },
        );
    }

    pub(crate) fn set_online(&self, is_online: bool) {
        self.shared.set_online(is_online);
    }

    /// Has the endpoint check its sockets and addresses, on the runtime, without waiting for it.
    pub(crate) fn network_changed(&self) {
        let shared = Arc::clone(&self.shared);
        self.runtime
            .spawn(async move { shared.endpoint.network_change().await });
    }

    pub(crate) fn link_count(&self) -> usize {
        lock(&self.shared.links).len()
    }

    /// Closes every link, telling the other peers at once rather than leaving them to time out, stops the runtime and
    /// saves the document a last time. The listener isn't called once this returns.
    pub(crate) fn close(self) {
        let Self {
            runtime,
            shared,
            replica,
            dialers,
            path,
        } = self;
        runtime.block_on(shared.endpoint.close());
        lock(&replica).merge_into(&shared.doc);
        drop(replica);
        drop(dialers);
        // Stopped first, so that the saving task isn't writing the same file.
        runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);
        if let Some(path) = path {
            let _ = save(&shared, &path);
        }
    }
}

async fn bind(alpn: Vec<u8>) -> io::Result<Endpoint> {
    let idle_timeout = IdleTimeout::try_from(IDLE_TIMEOUT).map_err(io::Error::other)?;
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(KEEP_ALIVE_INTERVAL)
        .max_idle_timeout(Some(idle_timeout))
        .build();
    // The minimal preset sets only the TLS provider: no relays and no address lookup, so nothing leaves the local
    // network.
    Endpoint::builder(presets::Minimal)
        .alpns(vec![alpn])
        .transport_config(transport)
        .bind()
        .await
        .map_err(io::Error::other)
}

/// Merges the UI's edits into the network's replica, in the order they were made, off the UI's thread.
async fn merge_local_updates(shared: Arc<Shared>, mut receiver: mpsc::UnboundedReceiver<Vec<u8>>) {
    while let Some(update) = receiver.recv().await {
        shared.merge_local(&update);
    }
}

/// Saves the document a moment after each change, local or remote. A save that fails is tried again at the next.
async fn save_changes(shared: Arc<Shared>, path: PathBuf, mut changes: watch::Receiver<u64>) {
    while changes.changed().await.is_ok() {
        sleep(SAVE_DELAY).await;
        changes.borrow_and_update();
        // ponytail: written on the runtime's thread, not a blocking one: a board's snapshot is kilobytes. A document
        // of megabytes would want `spawn_blocking`.
        let _ = save(&shared, &path);
    }
}

/// Writes a snapshot beside `path` and renames it over, so a crash mid-write leaves the last snapshot whole.
fn save(shared: &Shared, path: &Path) -> io::Result<()> {
    let snapshot = shared.doc.export(ExportMode::Snapshot).map_err(io::Error::other)?;
    // Named after the peer, so two peers saving at one path, as two documents with one name in an app do, never
    // write into the same file.
    let temporary = path.with_extension(format!("{}.tmp", shared.endpoint.id()));
    fs::write(&temporary, snapshot)?;
    fs::rename(&temporary, path)
}

/// Tells the listener whenever the endpoint's addresses change, as they do when a phone joins another network.
async fn watch_addresses(shared: Arc<Shared>) {
    let mut watcher = shared.endpoint.watch_addr();
    while watcher.updated().await.is_ok() {
        shared.listener.tell(LoroIrohEvent::Addresses);
    }
}

fn is_reachable_from_elsewhere(address: &SocketAddr) -> bool {
    let ip = address.ip();
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    match ip {
        std::net::IpAddr::V4(ip) => !ip.is_link_local(),
        std::net::IpAddr::V6(ip) => !ip.is_unicast_link_local(),
    }
}

/// Locks a mutex, carrying on if a thread panicked while holding it: nothing here is left half-changed by a panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
