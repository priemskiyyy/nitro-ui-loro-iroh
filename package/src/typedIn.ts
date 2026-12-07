import { Platform } from "nitro-ui-core";
import type { TextInputChange } from "nitro-ui-renderer";

/**
 * Whether all the text a keyboard marks is typed already. Android's keyboards mark the word being typed, which other
 * phones can have letter by letter. iOS also marks the prediction it shows after the cursor, which isn't typed until
 * it's taken.
 */
const isMarkedTextTyped = Platform.OS === "android";

/**
 * What's typed into a text input, as `change` reports it, and where the cursor is in it: on iOS, all but the marked
 * text after the cursor.
 */
export const typedIn = (
  change: TextInputChange
): { text: string; cursor: number | undefined } => {
  const marked = change.markedTextRange;
  const cursor = change.selectedTextRange?.end;
  if (marked === undefined || isMarkedTextTyped) {
    return { text: change.text, cursor };
  }
  // The cursor is never past where the prediction starts, so it stays where it is in what's typed.
  const predicted = Math.max(marked.start, cursor ?? marked.start);
  return {
    text:
      change.text.slice(0, predicted) +
      change.text.slice(Math.max(predicted, marked.end)),
    cursor,
  };
};
