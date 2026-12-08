package com.margelo.nitro.loroiroh

import android.widget.EditText
import com.margelo.nitro.core.Callback
import com.margelo.nitro.renderer.HybridTextInputSpec
import com.margelo.nitro.renderer.NativeView

/** Opens shared documents. NitroUI calls it on the main thread, where JavaScript calls modules and views live. */
class HybridLoroIroh : HybridLoroIrohSpec() {
  companion object : HybridLoroIrohSpec.Companion {
    override fun open(name: String, onChange: Callback<(change: Change) -> Unit>): HybridNativeDocumentSpec {
      checkMainThread()
      return HybridNativeDocument(name, onChange)
    }

    override fun select(input: HybridTextInputSpec, start: Double, end: Double) {
      checkMainThread()
      val editor =
        (input as NativeView).nativeState.view as? EditText
          ?: throw IllegalArgumentException("The text input has no text view.")
      val length = editor.length().toDouble()
      require(start % 1.0 == 0.0 && end % 1.0 == 0.0 && start >= 0 && start <= end && end <= length) {
        "A selection needs whole offsets within the text, the start first."
      }
      editor.setSelection(start.toInt(), end.toInt())
    }

    /** On Android, another phone's edit reaches a text input as a whole new text, once the keyboard composes nothing. */
    override fun replace(
      input: HybridTextInputSpec,
      index: Double,
      deleteCount: Double,
      text: String,
      selectionStart: Double,
      selectionEnd: Double,
    ): Boolean {
      checkMainThread()
      return false
    }
  }
}
