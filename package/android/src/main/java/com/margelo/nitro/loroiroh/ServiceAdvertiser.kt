package com.margelo.nitro.loroiroh

import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo

/**
 * Advertises the peer with Android's network service discovery, which speaks Bonjour, so iPhones find it as Android
 * phones do. The system's mDNS daemon does the multicast, so the app needs no multicast lock.
 */
internal class ServiceAdvertiser(private val nsd: NsdManager) {
  private var registration: NsdManager.RegistrationListener? = null

  /**
   * Advertises the peer, replacing what was advertised before. The service is named after the start of the id, which
   * Android renames should another phone have taken it.
   */
  fun advertise(room: String, id: String, port: Int, addresses: String) {
    stop()
    val info = NsdServiceInfo()
    info.serviceName = id.take(16)
    info.serviceType = BonjourService.TYPE
    info.port = port
    info.setAttribute(BonjourService.ROOM_KEY, room)
    info.setAttribute(BonjourService.ID_KEY, id)
    info.setAttribute(BonjourService.ADDRESSES_KEY, addresses)
    val listener =
      object : NsdManager.RegistrationListener {
        override fun onServiceRegistered(info: NsdServiceInfo) = Unit

        override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit

        override fun onServiceUnregistered(info: NsdServiceInfo) = Unit

        override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
      }
    registration = listener
    nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
  }

  fun stop() {
    val listener = registration ?: return
    registration = null
    try {
      nsd.unregisterService(listener)
    } catch (error: IllegalArgumentException) {
      // A registration that failed is already gone, and Android says so this way.
    }
  }
}
