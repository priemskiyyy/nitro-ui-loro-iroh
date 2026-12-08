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

  static func replace(
    input: any HybridTextInputSpec,
    index: Double,
    deleteCount: Double,
    text: String,
    selectionStart: Double,
    selectionEnd: Double
  ) throws -> Bool {
    dispatchPrecondition(condition: .onQueue(.main))
    guard let view = input.view as? UITextView else {
      return false
    }
    let storage = view.textStorage
    guard let index = Int(exactly: index), let deleteCount = Int(exactly: deleteCount),
      let selectionStart = Int(exactly: selectionStart), let selectionEnd = Int(exactly: selectionEnd),
      index >= 0, deleteCount >= 0, index + deleteCount <= storage.length, selectionStart >= 0,
      selectionStart <= selectionEnd, selectionEnd <= storage.length - deleteCount + text.utf16.count
    else {
      throw RuntimeError("A replacement needs whole offsets within the text.")
    }
    // The keyboard hears of the edit as it does of its own, so it drops what it had pending. Given a whole new text
    // instead, it would apply a pending autocorrection to the word being typed.
    let before = storage.string
    view.inputDelegate?.textWillChange(view)
    // As it hears, the keyboard can type the keys it was holding. Those are this phone's edit, which goes out first:
    // this one waits, as its offsets are off now.
    guard storage.string == before else {
      view.inputDelegate?.textDidChange(view)
      return false
    }
    storage.beginEditing()
    storage.replaceCharacters(
      in: NSRange(location: index, length: deleteCount),
      with: NSAttributedString(string: text, attributes: view.typingAttributes)
    )
    storage.endEditing()
    // The keyboard can type more as it hears the edit is done, so the selection is in its new place by then: UIKit's
    // own replace would move it past the edit.
    view.selectedRange = NSRange(location: selectionStart, length: selectionEnd - selectionStart)
    view.inputDelegate?.textDidChange(view)
    // Another phone's edit isn't this one's to undo, and older steps would undo at offsets that have moved.
    view.undoManager?.removeAllActions()
    // NitroUI lays the input out and hears of its text through the view's delegate, which an edit in code bypasses.
    view.delegate?.textViewDidChange?(view)
    return true
  }
}
