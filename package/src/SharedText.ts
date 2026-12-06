import type { Observable } from "./Observable";
import type { ObservableValue } from "./ObservableValue";
import type { TextEdit } from "./TextEdit";

/**
 * A text every phone with the document edits, as in a shared note. Typing at the same place on two phones keeps both
 * words, and edits made while apart merge when the phones link again. Positions count UTF-16 code units, as text
 * inputs do. `SharedTextInput` binds one to a text input, cursor and all.
 *
 * @example
 * ```ts
 * board.note.edit(0, 0, "Hello ");
 * ```
 */
export type SharedText = ObservableValue<string> &
  Observable<TextEdit> & {
    /**
     * Deletes `deleteCount` code units at `index` and inserts `text` there, here and on every linked phone. Returns
     * false, changing nothing, if the range runs past the end or splits a character in two.
     */
    edit: (index: number, deleteCount: number, text: string) => boolean;
  };
