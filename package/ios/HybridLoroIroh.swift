internal import NitroModules
internal import NitroUIRenderer
internal import UIKit

/// Opens shared documents. NitroUI calls it on the main thread, where JavaScript runs and UIKit lives.
final class HybridLoroIroh: HybridLoroIrohSpec {
  static func open(name: String, onChange: any Callback<Change, Void>) throws -> any HybridNativeDocumentSpec {
    dispatchPrecondition(condition: .onQueue(.main))
    return try HybridNativeDocument(name: name, onChange: onChange)
  }

  static func select(input: any HybridTextInputSpec, start: Double, end: Double) throws {
    dispatchPrecondition(condition: .onQueue(.main))
    guard let text = input.view as? UITextInput else {
      throw RuntimeError("The text input has no text view.")
    }
    guard let start = Int(exactly: start), let end = Int(exactly: end), start >= 0, start <= end,
      let startPosition = text.position(from: text.beginningOfDocument, offset: start),
      let endPosition = text.position(from: text.beginningOfDocument, offset: end)
    else {
      throw RuntimeError("A selection needs whole offsets within the text, the start first.")
    }
    text.selectedTextRange = text.textRange(from: startPosition, to: endPosition)
  }
}
