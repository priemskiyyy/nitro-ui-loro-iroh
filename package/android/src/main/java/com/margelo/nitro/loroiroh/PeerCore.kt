package com.margelo.nitro.loroiroh

import android.content.Context

/**
 * loro_iroh_core's C functions, through the JNI bridge in android/jni. A peer is a handle that only these functions
 * read, 0 if it couldn't be created. Strings cross as UTF-8 bytes, which the C functions take and return.
 */
internal object PeerCore {
  /**
   * A peer in `room` that saves its document at `path`. The first call also hands Rust `context`, the app's, which
   * iroh reads the network's settings through.
   */
  @JvmStatic external fun create(room: ByteArray, path: ByteArray, listener: PeerListener, context: Context): Long

  @JvmStatic external fun destroy(peer: Long)

  @JvmStatic external fun id(peer: Long): ByteArray

  @JvmStatic external fun port(peer: Long): Int

  @JvmStatic external fun addresses(peer: Long): ByteArray

  @JvmStatic external fun addRemote(peer: Long, id: ByteArray, addresses: ByteArray): Boolean

  @JvmStatic external fun setOnline(peer: Long, isOnline: Boolean)

  @JvmStatic external fun linkCount(peer: Long): Long

  @JvmStatic external fun networkChanged(peer: Long)

  @JvmStatic
  external fun spliceText(peer: Long, name: ByteArray, index: Long, deleteCount: Long, text: ByteArray): Boolean

  @JvmStatic external fun addEntry(peer: Long, name: ByteArray, value: ByteArray): ByteArray

  @JvmStatic external fun setEntry(peer: Long, name: ByteArray, key: ByteArray, value: ByteArray): Boolean

  @JvmStatic external fun deleteEntry(peer: Long, name: ByteArray, key: ByteArray): Boolean

  @JvmStatic external fun pull(peer: Long): ByteArray
}
