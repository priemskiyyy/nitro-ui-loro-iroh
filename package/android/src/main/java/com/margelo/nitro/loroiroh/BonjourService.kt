package com.margelo.nitro.loroiroh

/**
 * The DNS-SD service phones advertise and browse for, as on iOS, and the keys of its TXT record. The record carries the
 * room, the endpoint id and its addresses, so a phone that has it needs nothing else to dial.
 */
internal object BonjourService {
  const val TYPE = "_loroiroh._udp"
  const val ROOM_KEY = "room"
  const val ID_KEY = "id"
  const val ADDRESSES_KEY = "addrs"
}
