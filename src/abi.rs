//! The C functions Swift and Kotlin call.
//!
//! A peer is created once and lives as long as the screen that shows it. Strings cross as UTF-8 bytes with a length,
//! not NUL-terminated, since a peer may type a NUL like any other character. Positions in a text are in UTF-16
//! code units, as UIKit's and Android's text views count them. Map entries cross as JSON.

use std::ffi::c_void;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::ptr;
use std::slice;
use std::str::FromStr;

use iroh::{EndpointAddr, EndpointId};
use serde_json::Value;

use crate::peer::{Listener, Peer};
pub use crate::peer::{LoroIrohEvent, LoroIrohListener};

/// The most addresses a peer may be given at once. An advertisement holds a handful.
const MAX_REMOTE_ADDRESSES: usize = 16;

/// The longest a room's name may be: a DNS label's limit, which keeps it well inside a TXT record and an ALPN.
const MAX_ROOM_LENGTH: usize = 63;

/// A document, the endpoint that shares it, and its links. C sees it only through a pointer.
pub struct LoroIrohPeer(Peer);

/// UTF-8 bytes that Rust allocated, to be freed with `loro_iroh_string_free`.
#[repr(C)]
pub struct LoroIrohString {
    /// The first byte, or null when the length is 0.
    pub data: *mut u8,
    /// How many bytes there are.
    pub length: usize,
}

impl LoroIrohString {
    fn new(text: String) -> Self {
        if text.is_empty() {
            return Self {
                data: ptr::null_mut(),
                length: 0,
            };
        }
        let bytes = Box::into_raw(text.into_bytes().into_boxed_slice());
        Self {
            data: bytes.cast(),
            length: bytes.len(),
        }
    }
}

/// Hands Rust the JVM and the app's context, which iroh needs on Android to read the network's interfaces and DNS
/// servers. Call it before the first `loro_iroh_peer_create`.
///
/// # Safety
///
/// Call it once in the process's life. `vm` must be the process's `JavaVM`, and `context` a JNI global reference to an
/// `android.content.Context` that's never deleted.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_android_initialize(vm: *mut c_void, context: *mut c_void) {
    // SAFETY: the caller promises this is the only call, with a JVM and a context that outlive the process's peers.
    unsafe { ndk_context::initialize_android_context(vm, context) };
}

/// Creates a peer in the room `room`, listening on the local network, and linked to no one yet. Peers link only to
/// peers in the same room, which service discovery advertises too. `path`, unless it's empty, is a file the document
/// is loaded from now and saved to a moment after each change and on destroy; a file that doesn't parse is replaced.
/// `listener` is called with `context` from the peer's own threads whenever a remote edit changes the document, a link
/// comes up or goes down, or the endpoint's addresses change. Returns null if the room's name isn't 1 to 63 ASCII
/// letters, digits and dashes, a string isn't UTF-8, or the endpoint can't bind a socket.
///
/// # Safety
///
/// `room` must point to `room_length` bytes and `path` to `path_length`, unless the length is 0. `listener`, if given,
/// must be safe to call with `context` from any thread, from several at once, until `loro_iroh_peer_destroy` returns,
/// and must not call `loro_iroh_peer_destroy` itself. Destroy the peer with `loro_iroh_peer_destroy`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_create(
    room: *const u8,
    room_length: usize,
    path: *const u8,
    path_length: usize,
    listener: Option<LoroIrohListener>,
    context: *mut c_void,
) -> *mut LoroIrohPeer {
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (Some(room), Some(path)) = (unsafe { str_or_none(room, room_length) }, unsafe {
        str_or_none(path, path_length)
    }) else {
        return ptr::null_mut();
    };
    if !is_room_name(room) {
        return ptr::null_mut();
    }
    let path = (!path.is_empty()).then(|| PathBuf::from(path));
    // SAFETY: the caller promises the listener may be called with the context from any thread until the peer is
    // destroyed.
    let listener = unsafe { Listener::new(listener.unwrap_or(ignore), context) };
    match Peer::new(room, path, listener) {
        Ok(peer) => Box::into_raw(Box::new(LoroIrohPeer(peer))),
        Err(_) => ptr::null_mut(),
    }
}

/// Closes every link, telling the peers at the other end at once, and destroys the peer. The listener isn't called
/// once this returns.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`, not be in use on another thread, and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_destroy(peer: *mut LoroIrohPeer) {
    // SAFETY: the caller promises the peer came from `loro_iroh_peer_create` and gives up its pointer.
    let LoroIrohPeer(peer) = *unsafe { Box::from_raw(peer) };
    peer.close();
}

/// The peer's endpoint id: its public key, which other peers dial it by.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`. Free the string with `loro_iroh_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_id(peer: *const LoroIrohPeer) -> LoroIrohString {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    LoroIrohString::new(peer.id().to_string())
}

/// The UDP port the peer listens on, over IPv4, which service discovery advertises.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_port(peer: *const LoroIrohPeer) -> u16 {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    peer.port()
}

/// The addresses other phones can reach the peer at, as `ip:port` pairs separated by commas, short enough for a
/// DNS-SD TXT record's value. Advertise them again whenever the listener hears `LORO_IROH_EVENT_ADDRESSES`.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`. Free the string with `loro_iroh_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_addresses(peer: *const LoroIrohPeer) -> LoroIrohString {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    LoroIrohString::new(peer.advertised_addresses())
}

/// Keeps a link to another peer up from now on, dialing it at `addresses` whenever there's no link: what that peer's
/// `loro_iroh_peer_id` and `loro_iroh_peer_addresses` gave, as service discovery carried them. Hearing of the same
/// peer again replaces its addresses. Returns false, and changes nothing, if the id or an address doesn't parse, or
/// there are no addresses or more than 16. The peer's own id is accepted and ignored.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`. `id` must point to `id_length` bytes and `addresses` to
/// `addresses_length`, unless the length is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_add_remote(
    peer: *const LoroIrohPeer,
    id: *const u8,
    id_length: usize,
    addresses: *const u8,
    addresses_length: usize,
) -> bool {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    // SAFETY: the caller promises `id` points to `id_length` bytes.
    let id = unsafe { str_or_empty(id, id_length) };
    // SAFETY: the caller promises `addresses` points to `addresses_length` bytes.
    let addresses = unsafe { str_or_empty(addresses, addresses_length) };
    let Some(address) = parse_remote(id, addresses) else {
        return false;
    };
    peer.add_remote(address);
    true
}

/// Lets the peer link to others, or closes every link and keeps it from linking, as airplane mode would, until it's
/// online again. Edits go on meanwhile, and merge when the next link comes up.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_set_online(peer: *const LoroIrohPeer, is_online: bool) {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    peer.set_online(is_online);
}

/// How many peers this one has a link to now.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_link_count(peer: *const LoroIrohPeer) -> usize {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    peer.link_count()
}

/// Tells the peer the network may have changed, as when the app comes back to the foreground or the phone joins
/// another Wi-Fi, so that it checks its sockets and addresses now rather than on its own schedule.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_network_changed(peer: *const LoroIrohPeer) {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    peer.network_changed();
}

/// Deletes `delete_count` UTF-16 code units of the text `name` at `index`, inserts `text` there, and sends the edit
/// to every linked peer. The index counts in the text as the last pull left it, with this phone's own edits since.
/// Returns false, and changes nothing, if the range is past the text's end, splits a character in two, or a string
/// isn't UTF-8.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`, and each pointer must point to as many bytes as its length says,
/// unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_splice_text(
    peer: *const LoroIrohPeer,
    name: *const u8,
    name_length: usize,
    index: usize,
    delete_count: usize,
    text: *const u8,
    text_length: usize,
) -> bool {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (Some(name), Some(text)) = (unsafe { str_or_none(name, name_length) }, unsafe {
        str_or_none(text, text_length)
    }) else {
        return false;
    };
    peer.replica().splice_text(name, index, delete_count, text)
}

/// Adds `value`, JSON, to the map `name` under a new key, sends it to every linked peer, and returns the key, which
/// no other phone makes. The key is empty if a string isn't UTF-8 or the value isn't JSON.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`, and each pointer must point to as many bytes as its length says,
/// unless that's 0. Free the string with `loro_iroh_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_add_entry(
    peer: *const LoroIrohPeer,
    name: *const u8,
    name_length: usize,
    value: *const u8,
    value_length: usize,
) -> LoroIrohString {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (Some(name), Some(value)) = (unsafe { str_or_none(name, name_length) }, unsafe {
        json_or_none(value, value_length)
    }) else {
        return LoroIrohString::new(String::new());
    };
    LoroIrohString::new(peer.replica().add_entry(name, value).unwrap_or_default())
}

/// Makes the entry `key` of the map `name` equal `value`, JSON, and sends the change to every linked peer. An object
/// changes only the fields that differ, so another phone's change to a field this one left alone survives. Returns
/// false, changing nothing, if a string isn't UTF-8 or the value isn't JSON.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`, and each pointer must point to as many bytes as its length says,
/// unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_set_entry(
    peer: *const LoroIrohPeer,
    name: *const u8,
    name_length: usize,
    key: *const u8,
    key_length: usize,
    value: *const u8,
    value_length: usize,
) -> bool {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (Some(name), Some(key), Some(value)) = (
        unsafe { str_or_none(name, name_length) },
        // SAFETY: as above.
        unsafe { str_or_none(key, key_length) },
        // SAFETY: as above.
        unsafe { json_or_none(value, value_length) },
    ) else {
        return false;
    };
    peer.replica().set_entry(name, key, value).is_ok()
}

/// Deletes the entry `key` of the map `name`, and sends that to every linked peer. Returns false if there's no such
/// entry.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`, and each pointer must point to as many bytes as its length says,
/// unless that's 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_delete_entry(
    peer: *const LoroIrohPeer,
    name: *const u8,
    name_length: usize,
    key: *const u8,
    key_length: usize,
) -> bool {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    // SAFETY: the caller promises each pointer points to its length in bytes.
    let (name, key) = (unsafe { str_or_empty(name, name_length) }, unsafe {
        str_or_empty(key, key_length)
    });
    peer.replica().delete_entry(name, key)
}

/// Brings other phones' edits into the UI's replica, and returns it as JSON: `{"values", "splices"}`. `values` holds
/// every root container's value by name, a text as a string and a map as an object, as other phones wrote them.
/// `splices` holds, for each text that changed, the splices that turn the text the last pull returned into this one,
/// each `{"index", "deleteCount", "text"}` in UTF-16 code units and applying to the text the ones before it left, so
/// the UI can move its cursor with them. Returns an empty string if the network's replica couldn't be read.
///
/// # Safety
///
/// `peer` must come from `loro_iroh_peer_create`. Free the string with `loro_iroh_string_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_peer_pull(peer: *const LoroIrohPeer) -> LoroIrohString {
    // SAFETY: the caller promises a live peer.
    let LoroIrohPeer(peer) = unsafe { &*peer };
    LoroIrohString::new(peer.pull().unwrap_or_default())
}

/// Frees a string a peer returned.
///
/// # Safety
///
/// `string` must come from one of these functions, and not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn loro_iroh_string_free(string: LoroIrohString) {
    if string.data.is_null() {
        return;
    }
    // SAFETY: the caller promises the bytes came from `LoroIrohString::new`, which leaked a boxed slice of this
    // length.
    drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(string.data, string.length)) });
}

fn is_room_name(room: &str) -> bool {
    (1..=MAX_ROOM_LENGTH).contains(&room.len()) && room.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn parse_remote(id: &str, addresses: &str) -> Option<EndpointAddr> {
    let id = EndpointId::from_str(id).ok()?;
    let addresses = addresses
        .split(',')
        .map(SocketAddr::from_str)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if addresses.is_empty() || addresses.len() > MAX_REMOTE_ADDRESSES {
        return None;
    }
    Some(
        addresses
            .into_iter()
            .fold(EndpointAddr::new(id), EndpointAddr::with_ip_addr),
    )
}

unsafe extern "C" fn ignore(_context: *mut c_void, _event: LoroIrohEvent) {}

/// # Safety
///
/// `bytes` must point to `length` bytes, unless `length` is 0.
unsafe fn str_or_none<'a>(bytes: *const u8, length: usize) -> Option<&'a str> {
    if length == 0 {
        return Some("");
    }
    // SAFETY: the caller promises `bytes` points to `length` bytes.
    std::str::from_utf8(unsafe { slice::from_raw_parts(bytes, length) }).ok()
}

/// The JSON in `length` bytes at `bytes`, or `None` if they aren't JSON.
///
/// # Safety
///
/// `bytes` must point to `length` bytes, unless `length` is 0.
unsafe fn json_or_none(bytes: *const u8, length: usize) -> Option<Value> {
    // SAFETY: the caller promises `bytes` points to `length` bytes.
    serde_json::from_str(unsafe { str_or_none(bytes, length) }?).ok()
}

/// Like `str_or_none`, with bytes that aren't UTF-8 read as nothing, which then fails to parse.
///
/// # Safety
///
/// `bytes` must point to `length` bytes, unless `length` is 0.
unsafe fn str_or_empty<'a>(bytes: *const u8, length: usize) -> &'a str {
    // SAFETY: the caller promises `bytes` points to `length` bytes.
    unsafe { str_or_none(bytes, length) }.unwrap_or_default()
}
