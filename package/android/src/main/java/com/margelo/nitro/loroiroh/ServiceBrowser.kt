package com.margelo.nitro.loroiroh

import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper

/**
 * Browses for other peers in a room with network service discovery, and passes on each one's id and addresses from
 * its TXT record, on the main thread, where the peer is used. Discovery finds a service by name only, and Android looks
 * services up one at a time, so found services wait in line for theirs. A phone whose addresses change advertises
 * again, which discovery reports as a service lost and found. The peer itself is found too, and Rust ignores it.
 */
internal class ServiceBrowser(
  private val nsd: NsdManager,
  private val room: String,
  private val onFound: (id: String, addresses: String) -> Unit,
) {
  private val main = Handler(Looper.getMainLooper())

  /** The names of the services found and not lost since. */
  private val found = mutableSetOf<String>()

  /** Services found and not looked up yet, by name, the first found first. */
  private val waiting = linkedMapOf<String, NsdServiceInfo>()
  private var isResolving = false
  private var isStopped = false

  private val discovery =
    object : NsdManager.DiscoveryListener {
      override fun onServiceFound(info: NsdServiceInfo) {
        main.post {
          found += info.serviceName
          waiting[info.serviceName] = info
          resolveNext()
        }
      }

      override fun onServiceLost(info: NsdServiceInfo) {
        main.post {
          found -= info.serviceName
          waiting.remove(info.serviceName)
        }
      }

      override fun onDiscoveryStarted(serviceType: String) = Unit

      override fun onDiscoveryStopped(serviceType: String) = Unit

      override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) = Unit

      override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
    }

  init {
    nsd.discoverServices(BonjourService.TYPE, NsdManager.PROTOCOL_DNS_SD, discovery)
  }

  fun stop() {
    isStopped = true
    try {
      nsd.stopServiceDiscovery(discovery)
    } catch (error: IllegalArgumentException) {
      // Discovery that failed to start is already stopped, and Android says so this way.
    }
  }

  private fun resolveNext() {
    if (isStopped || isResolving) return
    val name = waiting.keys.firstOrNull() ?: return
    val info = waiting.remove(name) ?: return
    isResolving = true
    // Android 14's replacement, a callback for each service, isn't there before it, and this works on every version.
    @Suppress("DEPRECATION")
    nsd.resolveService(
      info,
      object : NsdManager.ResolveListener {
        override fun onServiceResolved(resolved: NsdServiceInfo) {
          main.post {
            isResolving = false
            val attributes = resolved.attributes.mapValues { it.value?.toString(Charsets.UTF_8) }
            val id = attributes[BonjourService.ID_KEY]
            val addresses = attributes[BonjourService.ADDRESSES_KEY]
            val isInRoom = attributes[BonjourService.ROOM_KEY] == room
            if (!isStopped && isInRoom && id != null && addresses != null) onFound(id, addresses)
            resolveNext()
          }
        }

        override fun onResolveFailed(failed: NsdServiceInfo, errorCode: Int) {
          main.post {
            isResolving = false
            // Back in line, after a moment, unless discovery has lost it meanwhile.
            main.postDelayed(
              {
                if (name in found) waiting.putIfAbsent(name, info)
                resolveNext()
              },
              RETRY_MILLISECONDS,
            )
          }
        }
      },
    )
  }

  private companion object {
    const val RETRY_MILLISECONDS = 1_000L
  }
}
