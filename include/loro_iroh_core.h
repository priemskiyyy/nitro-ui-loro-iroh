// The C ABI of loro_iroh_core, the Rust crate at the root of this repository. src/abi.rs documents each function,
// and its doc comments are the contract: keep the two in step.

#ifndef LORO_IROH_CORE_H
#define LORO_IROH_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// The Swift module that imports this header builds with C++ interoperability, which would otherwise expect
// C++-mangled names that Rust doesn't export.
#ifdef __cplusplus
extern "C" {
#endif

/// A document, the iroh endpoint that shares it, and its links to other peers, opaque to C.
typedef struct LoroIrohPeer LoroIrohPeer;

/// What a listener hears about.
typedef enum LoroIrohEvent {
  /// Another peer's edits changed the document. Told once, the listener isn't told again until the document is
  /// pulled, so a burst of edits costs the UI one pull rather than one for each frame that brought them.
  LORO_IROH_EVENT_DOCUMENT = 0,
  /// A link to another peer came up or went down.
  LORO_IROH_EVENT_LINKS = 1,
  /// The endpoint's addresses changed, so what's advertised should change too.
  LORO_IROH_EVENT_ADDRESSES = 2,
} LoroIrohEvent;

/// Called from the peer's own threads, never from the one that created it.
typedef void (*LoroIrohListener)(void *_Nullable context, LoroIrohEvent event);

/// UTF-8 bytes that Rust allocated, not NUL-terminated. Free them with loro_iroh_string_free.
typedef struct LoroIrohString {
  uint8_t *_Nullable data;
  size_t length;
} LoroIrohString;

#ifdef __ANDROID__
/// Hands Rust the JVM and the app's context, which iroh needs on Android to read the network's interfaces and DNS
/// servers. Call it once in the process's life, before the first loro_iroh_peer_create, with a JNI global reference
/// to an android.content.Context that's never deleted.
void loro_iroh_android_initialize(void *_Nonnull vm, void *_Nonnull context);
#endif

/// Creates a peer in the room `room`, listening on the local network, and linked to no one yet: it links only to peers
/// in the same room. Unless `path` is empty, the document is loaded from that file, and saved there a moment after
/// each change and on destroy. The listener is called with the context from the peer's own threads, and must not
/// destroy the peer. Returns NULL if the room's name isn't 1 to 63 ASCII letters, digits and dashes, a string isn't
/// UTF-8, or the endpoint can't bind a socket.
LoroIrohPeer *_Nullable loro_iroh_peer_create(const uint8_t *_Nullable room, size_t room_length,
                                              const uint8_t *_Nullable path, size_t path_length,
                                              LoroIrohListener _Nullable listener, void *_Nullable context);

/// Closes every link, telling the peers at the other end at once, and destroys the peer. The listener isn't called
/// once this returns.
void loro_iroh_peer_destroy(LoroIrohPeer *_Nonnull peer);

/// The peer's endpoint id: its public key, which other peers dial it by.
LoroIrohString loro_iroh_peer_id(const LoroIrohPeer *_Nonnull peer);

/// The UDP port the peer listens on, over IPv4, which service discovery advertises.
uint16_t loro_iroh_peer_port(const LoroIrohPeer *_Nonnull peer);

/// The addresses other phones can reach the peer at, as ip:port pairs separated by commas, short enough for a
/// DNS-SD TXT record's value. Advertise them again whenever the listener hears LORO_IROH_EVENT_ADDRESSES.
LoroIrohString loro_iroh_peer_addresses(const LoroIrohPeer *_Nonnull peer);

/// Keeps a link to another peer up from now on, dialing it at its addresses whenever there's no link. Hearing of the
/// same peer again replaces its addresses. Returns false, changing nothing, if the id or an address doesn't parse,
/// or there are no addresses or more than 16.
bool loro_iroh_peer_add_remote(const LoroIrohPeer *_Nonnull peer, const uint8_t *_Nullable id, size_t id_length,
                               const uint8_t *_Nullable addresses, size_t addresses_length);

/// Lets the peer link to others, or closes every link and keeps it from linking, as airplane mode would, until it's
/// online again. Edits go on meanwhile, and merge when the next link comes up.
void loro_iroh_peer_set_online(const LoroIrohPeer *_Nonnull peer, bool is_online);

/// How many peers this one has a link to now.
size_t loro_iroh_peer_link_count(const LoroIrohPeer *_Nonnull peer);

/// Tells the peer the network may have changed, as when the app comes back to the foreground or the phone joins
/// another Wi-Fi, so that it checks its sockets and addresses now rather than on its own schedule.
void loro_iroh_peer_network_changed(const LoroIrohPeer *_Nonnull peer);

/// Deletes delete_count UTF-16 code units of the text name at index, inserts text there, and sends the edit to every
/// linked peer. The index counts in the text as the last pull left it, with this phone's own edits since. Returns
/// false, changing nothing, if the range is past the end, splits a character, or a string isn't UTF-8.
bool loro_iroh_peer_splice_text(const LoroIrohPeer *_Nonnull peer, const uint8_t *_Nullable name, size_t name_length,
                                size_t index, size_t delete_count, const uint8_t *_Nullable text, size_t text_length);

/// Adds value, JSON, to the map name under a new key that no other phone makes, and returns the key, which is empty if
/// a string isn't UTF-8 or the value isn't JSON.
LoroIrohString loro_iroh_peer_add_entry(const LoroIrohPeer *_Nonnull peer, const uint8_t *_Nullable name,
                                        size_t name_length, const uint8_t *_Nullable value, size_t value_length);

/// Makes the entry key of the map name equal value, JSON. An object changes only the fields that differ, so another
/// phone's change to a field this one left alone survives. Returns false, changing nothing, if a string isn't UTF-8 or
/// the value isn't JSON.
bool loro_iroh_peer_set_entry(const LoroIrohPeer *_Nonnull peer, const uint8_t *_Nullable name, size_t name_length,
                              const uint8_t *_Nullable key, size_t key_length, const uint8_t *_Nullable value,
                              size_t value_length);

/// Deletes the entry key of the map name. Returns false if there's no such entry.
bool loro_iroh_peer_delete_entry(const LoroIrohPeer *_Nonnull peer, const uint8_t *_Nullable name, size_t name_length,
                                 const uint8_t *_Nullable key, size_t key_length);

/// Brings other phones' edits into the UI's replica, and returns it as JSON: {"values", "splices"}. values holds every
/// root container's value by name, a text as a string and a map as an object, as other phones wrote them. splices
/// holds, for each text that changed, the splices that turn the text the last pull returned into this one, each
/// {"index", "deleteCount", "text"} in UTF-16 code units and applying to the text the ones before it left. Empty if
/// the network's replica couldn't be read.
LoroIrohString loro_iroh_peer_pull(const LoroIrohPeer *_Nonnull peer);

/// Frees a string a peer returned.
void loro_iroh_string_free(LoroIrohString string);

#ifdef __cplusplus
}
#endif

#endif
