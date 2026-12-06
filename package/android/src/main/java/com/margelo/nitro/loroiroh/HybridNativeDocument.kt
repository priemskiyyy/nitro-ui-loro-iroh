package com.margelo.nitro.loroiroh

import android.net.nsd.NsdManager
import java.io.File
import android.os.Handler
import android.os.Looper
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import com.margelo.nitro.core.Callback
import com.margelo.nitro.core.callAndForget
import com.margelo.nitro.renderer.AndroidHost

/**
 * A document shared on the local network: a Rust peer, advertised and found with network service discovery.
 * Everything here runs on the main thread, where NitroUI calls in, so the peer is never used from two threads at once
 * and is never used after it's closed. The peer's own threads do the networking and the merging, and only tell this
 * object about it.
 */
class HybridNativeDocument(private val name: String, private val onChange: Callback<(change: Change) -> Unit>) :
  HybridNativeDocumentSpec() {
  private val main = Handler(Looper.getMainLooper())
  private val context = AndroidHost.activity.applicationContext
  private val nsd = context.getSystemService(NsdManager::class.java)
  private val advertiser = ServiceAdvertiser(nsd)
  private var browser: ServiceBrowser? = null
  private val lifecycle = AndroidHost.activity.lifecycle

  // Android may freeze the app in the background, and the Wi-Fi may have changed meanwhile, so coming back the peer
  // checks its sockets and addresses, and discovery starts over. Added to a started activity, the observer hears
  // ON_START at once, which advertises and browses the first time.
  private val foreground = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_START) wake() }

  /** The Rust peer's handle, 0 once closed. Created last, since its threads may call `hear` straight away. */
  private var peer =
    PeerCore.create(
      name.utf8(),
      File(context.filesDir, "SharedDocuments/$name.loro").path.utf8(),
      PeerListener(::hear),
      context,
    )

  init {
    checkMainThread()
    check(peer != 0L) { "The peer couldn't open a socket on the local network." }
    lifecycle.addObserver(foreground)
  }

  override fun getId(): String = PeerCore.id(openPeer()).toString(Charsets.UTF_8)

  override fun getPort(): Double = PeerCore.port(openPeer()).toDouble()

  override fun getLinkCount(): Double = PeerCore.linkCount(openPeer()).toDouble()

  override fun pull(): String = PeerCore.pull(openPeer()).toString(Charsets.UTF_8)

  override fun spliceText(name: String, index: Double, deleteCount: Double, text: String): Boolean {
    val peer = openPeer()
    require(isCount(index) && isCount(deleteCount)) { "A splice needs a whole, non-negative index and count." }
    return PeerCore.spliceText(peer, name.utf8(), index.toLong(), deleteCount.toLong(), text.utf8())
  }

  override fun addEntry(name: String, value: String): String =
    PeerCore.addEntry(openPeer(), name.utf8(), value.utf8()).toString(Charsets.UTF_8)

  override fun setEntry(name: String, key: String, value: String): Boolean =
    PeerCore.setEntry(openPeer(), name.utf8(), key.utf8(), value.utf8())

  override fun deleteEntry(name: String, key: String): Boolean =
    PeerCore.deleteEntry(openPeer(), name.utf8(), key.utf8())

  override fun setOnline(isOnline: Boolean) {
    PeerCore.setOnline(openPeer(), isOnline)
  }

  override fun addRemote(id: String, addresses: String): Boolean =
    PeerCore.addRemote(openPeer(), id.utf8(), addresses.utf8())

  override fun close() {
    checkMainThread()
    lifecycle.removeObserver(foreground)
    browser?.stop()
    browser = null
    advertiser.stop()
    if (peer == 0L) return
    PeerCore.destroy(peer)
    peer = 0L
  }

  private fun openPeer(): Long {
    checkMainThread()
    check(peer != 0L) { "The document is closed." }
    return peer
  }

  private fun wake() {
    if (peer == 0L) return
    PeerCore.networkChanged(peer)
    advertise()
    browse()
  }

  /** Called on the peer's own threads. */
  private fun hear(event: Int) {
    if (event == PeerListener.DOCUMENT) {
      onChange.callAndForget(Change.DOCUMENT)
      return
    }
    if (event == PeerListener.LINKS) {
      onChange.callAndForget(Change.LINKS)
      return
    }
    if (event == PeerListener.ADDRESSES) main.post { advertise() }
  }

  private fun advertise() {
    if (peer == 0L) return
    val addresses = PeerCore.addresses(peer).toString(Charsets.UTF_8)
    advertiser.advertise(name, getId(), PeerCore.port(peer), addresses)
  }

  /** Starts browsing for other phones, replacing a browser that may have stopped while the app was away. */
  private fun browse() {
    browser?.stop()
    browser =
      ServiceBrowser(nsd, name) { id, addresses ->
        if (peer != 0L) PeerCore.addRemote(peer, id.utf8(), addresses.utf8())
      }
  }

  private fun String.utf8(): ByteArray = toByteArray(Charsets.UTF_8)

  private fun isCount(value: Double): Boolean = value >= 0 && value % 1.0 == 0.0

  companion object : HybridNativeDocumentSpec.Companion
}
