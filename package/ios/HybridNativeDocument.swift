internal import Foundation
internal import LoroIrohCore
internal import NitroModules
internal import UIKit

/// A document shared on the local network: a Rust peer, advertised and found through Bonjour. Everything here runs on
/// the main thread, where JavaScript calls in, so the peer is never used from two threads at once and is never used
/// after it's closed. The peer's own threads do the networking and the merging, and only tell this object about it.
final class HybridNativeDocument: HybridNativeDocumentSpec {
  private var peer: Peer?
  private let name: String
  private let onChange: any Callback<Change, Void>
  private let advertiser = ServiceAdvertiser()
  private var browser: ServiceBrowser?
  private var foregroundObserver: (any NSObjectProtocol)?

  init(name: String, onChange: any Callback<Change, Void>) throws {
    self.name = name
    self.onChange = onChange
    let listener = PeerListener()
    // Application Support is backed up and kept across updates, and it isn't shown to the user as Documents is.
    let folder = try FileManager.default.url(
      for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
    let path = folder.appendingPathComponent("SharedDocuments/\(name).loro").path
    let peer = try Peer(room: name, path: path, listener: listener)
    self.peer = peer
    try super.init()
    listener.onEvent = { [weak self] event in self?.hear(event) }
    advertise()
    browse()
    // iOS suspends the app in the background and may reclaim its sockets, and the Wi-Fi may have changed meanwhile,
    // so coming back the peer checks its sockets and addresses, and discovery starts over.
    foregroundObserver = NotificationCenter.default.addObserver(
      forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.wake()
    }
  }

  func getId() throws -> String {
    try openPeer().id
  }

  func getPort() throws -> Double {
    Double(try openPeer().port)
  }

  func getLinkCount() throws -> Double {
    Double(try openPeer().linkCount)
  }

  func pull() throws -> String {
    try openPeer().pull()
  }

  func spliceText(name: String, index: Double, deleteCount: Double, text: String) throws -> Bool {
    let peer = try openPeer()
    guard let index = Int(exactly: index), let deleteCount = Int(exactly: deleteCount), index >= 0, deleteCount >= 0
    else {
      throw RuntimeError("A splice needs a whole, non-negative index and count.")
    }
    return peer.spliceText(name: name, index: index, deleteCount: deleteCount, text: text)
  }

  func addEntry(name: String, value: String) throws -> String {
    try openPeer().addEntry(name: name, value: value)
  }

  func setEntry(name: String, key: String, value: String) throws -> Bool {
    try openPeer().setEntry(name: name, key: key, value: value)
  }

  func deleteEntry(name: String, key: String) throws -> Bool {
    try openPeer().deleteEntry(name: name, key: key)
  }

  func setOnline(isOnline: Bool) throws {
    try openPeer().setOnline(isOnline)
  }

  func addRemote(id: String, addresses: String) throws -> Bool {
    try openPeer().addRemote(id: id, addresses: addresses)
  }

  func close() throws {
    dispatchPrecondition(condition: .onQueue(.main))
    if let foregroundObserver {
      NotificationCenter.default.removeObserver(foregroundObserver)
    }
    foregroundObserver = nil
    browser?.stop()
    browser = nil
    advertiser.stop()
    peer?.close()
    peer = nil
  }

  private func openPeer() throws -> Peer {
    dispatchPrecondition(condition: .onQueue(.main))
    guard let peer else {
      throw RuntimeError("The document is closed.")
    }
    return peer
  }

  private func wake() {
    guard let peer else {
      return
    }
    peer.networkChanged()
    advertise()
    browse()
  }

  /// Called on the peer's own threads.
  private func hear(_ event: LoroIrohEvent) {
    if event == LORO_IROH_EVENT_DOCUMENT {
      onChange.callAndForget(.document)
      return
    }
    if event == LORO_IROH_EVENT_LINKS {
      onChange.callAndForget(.links)
      return
    }
    if event == LORO_IROH_EVENT_ADDRESSES {
      DispatchQueue.main.async { [weak self] in self?.advertise() }
    }
  }

  private func advertise() {
    guard let peer else {
      return
    }
    #if targetEnvironment(simulator)
      // Simulators share the Mac's network stack, whose firewall can drop LAN traffic to apps it hasn't been told to
      // allow. Loopback isn't filtered, and every simulator on the Mac shares it, so that's where they find each other.
      let addresses = "127.0.0.1:\(peer.port)"
    #else
      let addresses = peer.addresses
    #endif
    advertiser.advertise(room: name, id: peer.id, port: peer.port, addresses: addresses)
  }

  /// Starts browsing for other phones, replacing a browser that may have stopped while the app was away.
  private func browse() {
    browser?.stop()
    browser = ServiceBrowser(room: name) { [weak self] id, addresses in
      _ = self?.peer?.addRemote(id: id, addresses: addresses)
    }
  }
}
