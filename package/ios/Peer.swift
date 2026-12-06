internal import Foundation
internal import LoroIrohCore
internal import NitroModules

/// The Rust peer: a document, the iroh endpoint that shares it, and its links. Only the main thread uses it.
final class Peer {
  private var pointer: OpaquePointer?
  /// Retained for as long as Rust may call the listener, which is until the peer is destroyed.
  private let listener: Unmanaged<PeerListener>

  /// A peer in `room` that saves its document at `path`.
  init(room: String, path: String, listener: PeerListener) throws {
    let retained = Unmanaged.passRetained(listener)
    let created = Self.withBytes(of: room) { roomBytes in
      Self.withBytes(of: path) { pathBytes in
        loro_iroh_peer_create(
          roomBytes.baseAddress, roomBytes.count, pathBytes.baseAddress, pathBytes.count, PeerListener.trampoline,
          retained.toOpaque())
      }
    }
    guard let pointer = created else {
      retained.release()
      throw RuntimeError("The peer couldn't open a socket on the local network.")
    }
    self.pointer = pointer
    self.listener = retained
  }

  deinit {
    close()
  }

  var id: String {
    guard let pointer else {
      return ""
    }
    return loro_iroh_peer_id(pointer).consumed()
  }

  var port: UInt16 {
    guard let pointer else {
      return 0
    }
    return loro_iroh_peer_port(pointer)
  }

  var addresses: String {
    guard let pointer else {
      return ""
    }
    return loro_iroh_peer_addresses(pointer).consumed()
  }

  var linkCount: Int {
    guard let pointer else {
      return 0
    }
    return loro_iroh_peer_link_count(pointer)
  }

  func pull() -> String {
    guard let pointer else {
      return ""
    }
    return loro_iroh_peer_pull(pointer).consumed()
  }

  func spliceText(name: String, index: Int, deleteCount: Int, text: String) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: name) { nameBytes in
      Self.withBytes(of: text) { textBytes in
        loro_iroh_peer_splice_text(
          pointer, nameBytes.baseAddress, nameBytes.count, index, deleteCount, textBytes.baseAddress, textBytes.count)
      }
    }
  }

  func addEntry(name: String, value: String) -> String {
    guard let pointer else {
      return ""
    }
    return Self.withBytes(of: name) { nameBytes in
      Self.withBytes(of: value) { valueBytes in
        loro_iroh_peer_add_entry(
          pointer, nameBytes.baseAddress, nameBytes.count, valueBytes.baseAddress, valueBytes.count
        ).consumed()
      }
    }
  }

  func setEntry(name: String, key: String, value: String) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: name) { nameBytes in
      Self.withBytes(of: key) { keyBytes in
        Self.withBytes(of: value) { valueBytes in
          loro_iroh_peer_set_entry(
            pointer, nameBytes.baseAddress, nameBytes.count, keyBytes.baseAddress, keyBytes.count,
            valueBytes.baseAddress, valueBytes.count)
        }
      }
    }
  }

  func deleteEntry(name: String, key: String) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: name) { nameBytes in
      Self.withBytes(of: key) { keyBytes in
        loro_iroh_peer_delete_entry(pointer, nameBytes.baseAddress, nameBytes.count, keyBytes.baseAddress, keyBytes.count)
      }
    }
  }

  func networkChanged() {
    guard let pointer else {
      return
    }
    loro_iroh_peer_network_changed(pointer)
  }

  func setOnline(_ isOnline: Bool) {
    guard let pointer else {
      return
    }
    loro_iroh_peer_set_online(pointer, isOnline)
  }

  func addRemote(id: String, addresses: String) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: id) { idBytes in
      Self.withBytes(of: addresses) { addressBytes in
        loro_iroh_peer_add_remote(
          pointer, idBytes.baseAddress, idBytes.count, addressBytes.baseAddress, addressBytes.count)
      }
    }
  }

  /// Closes every link and destroys the Rust peer. Rust calls the listener no more once this returns.
  func close() {
    guard let pointer else {
      return
    }
    self.pointer = nil
    loro_iroh_peer_destroy(pointer)
    listener.release()
  }

  /// Hands Rust a string's UTF-8 bytes, which it copies before returning.
  private static func withBytes<Result>(of text: String, _ body: (UnsafeBufferPointer<UInt8>) -> Result) -> Result {
    var text = text
    return text.withUTF8(body)
  }
}
