package com.margelo.nitro.loroiroh

import android.os.Looper

/** Stops a call made off the main thread, where NitroUI calls modules and the peer is used. */
internal fun checkMainThread() {
  check(Looper.myLooper() == Looper.getMainLooper()) { "LoroIroh is used only on the main thread." }
}
