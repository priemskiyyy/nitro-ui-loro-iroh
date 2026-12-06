/// The DNS-SD service phones advertise and browse for, as Info.plist's NSBonjourServices lists it, and the keys of
/// its TXT record. The record carries the room, the endpoint id and its addresses, so finding a phone needs no further
/// lookup.
enum BonjourService {
  static let type = "_loroiroh._udp"
  static let roomKey = "room"
  static let idKey = "id"
  static let addressesKey = "addrs"
}
