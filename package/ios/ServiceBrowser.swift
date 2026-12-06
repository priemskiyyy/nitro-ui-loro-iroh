internal import Foundation
internal import Network

/// Browses for other peers in a room through Bonjour, and passes on each one's id and addresses from its TXT record,
/// again whenever the record changes, on the main thread, where the peer is used. Results come rarely, so the main thread
/// can take them. The peer itself is found too, and Rust ignores it.
final class ServiceBrowser {
  private let browser: NWBrowser

  init(room: String, onFound: @escaping (_ id: String, _ addresses: String) -> Void) {
    browser = NWBrowser(for: .bonjourWithTXTRecord(type: BonjourService.type, domain: nil), using: NWParameters())
    browser.browseResultsChangedHandler = { results, _ in
      for result in results {
        guard case .bonjour(let record) = result.metadata, record[BonjourService.roomKey] == room,
          let id = record[BonjourService.idKey],
          let addresses = record[BonjourService.addressesKey]
        else {
          continue
        }
        onFound(id, addresses)
      }
    }
    browser.start(queue: .main)
  }

  func stop() {
    browser.cancel()
  }
}
