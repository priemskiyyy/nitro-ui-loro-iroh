internal import Foundation
internal import LoroIrohCore

/// Hears a Rust peer's events, on the peer's own threads, and hands them to whoever set `onEvent`.
final class PeerListener: @unchecked Sendable {
  /// The C function Rust calls, with a retained listener as its context.
  static let trampoline: LoroIrohListener = { context, event in
    guard let context else {
      return
    }
    Unmanaged<PeerListener>.fromOpaque(context).takeUnretainedValue().hear(event)
  }

  private let lock = NSLock()
  private var handler: ((LoroIrohEvent) -> Void)?

  /// Set once the listener's owner exists, which is after the peer is created.
  var onEvent: ((LoroIrohEvent) -> Void)? {
    get { lock.withLock { handler } }
    set { lock.withLock { handler = newValue } }
  }

  private func hear(_ event: LoroIrohEvent) {
    onEvent?(event)
  }
}
