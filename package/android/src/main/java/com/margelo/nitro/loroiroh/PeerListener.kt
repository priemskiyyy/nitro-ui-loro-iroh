package com.margelo.nitro.loroiroh

import androidx.annotation.Keep

/** Hears a Rust peer's events, on the peer's own threads, and hands them to `onEvent`. */
@Keep
internal class PeerListener(private val onEvent: (event: Int) -> Unit) {
  /** The JNI bridge calls this by its name, which minification keeps. */
  @Keep
  fun hear(event: Int) {
    onEvent(event)
  }

  /** The events, as loro_iroh_core.h numbers them. */
  companion object {
    const val DOCUMENT = 0
    const val LINKS = 1
    const val ADDRESSES = 2
  }
}
