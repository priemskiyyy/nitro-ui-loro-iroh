import type React from "react";
import { useImperativeHandle, useRef } from "react";
import {
  TextInput,
  type TextInputChange,
  type TextInputProps,
  type TextInputRef,
} from "nitro-ui-renderer";

import { editBetween } from "./editBetween";
import { LoroIroh } from "./LoroIroh.nitro";
import { moveThroughSplices } from "./moveThroughSplices";
import { moveThroughTyping } from "./moveThroughTyping";
import { placeThroughSplices } from "./placeThroughSplices";
import type { SharedText } from "./SharedText";
import type { Splice } from "./Splice";
import { typedIn } from "./typedIn";
import { useSharedEffect } from "./useSharedEffect";

/** The props the binding sets itself, which its own props leave out. */
type BoundProps = {
  defaultValue: unknown;
  onTextChanged: unknown;
  ref: unknown;
};

export type SharedTextInputProps = Omit<TextInputProps, keyof BoundProps> & {
  /** The shared text the input shows and edits. */
  text: SharedText;
  /** The text input itself, to focus it or read what it shows. Setting its text bypasses the shared text. */
  ref?: React.Ref<TextInputRef | null>;
};

/**
 * A text input bound to a shared text: what's typed goes to every linked phone as it's typed, and what they type lands
 * here with the cursor kept by the character it was by. It's uncontrolled, so typing never waits on a render.
 *
 * A text input can't take new text while its keyboard marks some, as Android's keyboards do with the word being typed
 * and iOS does with the prediction it shows. Edits from elsewhere wait for the keyboard to let go, and what's typed
 * meanwhile waits with them, then goes out placed past them. On iOS they land in place, as a keyboard's own edits do:
 * given a whole new text, the keyboard would apply an autocorrection it had pending to the word being typed.
 *
 * @example
 * ```tsx
 * <SharedTextInput text={board.note} multiline placeholder="A note you both write…" />
 * ```
 */
const SharedTextInput: React.FunctionComponent<SharedTextInputProps> = ({
  text,
  ref,
  ...props
}) => {
  const input = useRef<TextInputRef>(null);
  useImperativeHandle<TextInputRef | null, TextInputRef | null>(
    ref,
    () => input.current,
    []
  );
  // What's typed in the input, as it was after the last edit the input reported or the last text it was given.
  const shown = useRef(text.get());
  // The edits from elsewhere waiting for the keyboard to let go, which turn `shown` into the shared text.
  const unshown = useRef<Splice[]>([]);
  // Whether the shared text is taking the input's own edit, which is on screen already.
  const isSending = useRef(false);
  // Whether the input is being given the shared text, which it reports as changes of its own.
  const isShowing = useRef(false);

  /**
   * Gives the input the shared text, with its selection moved by `move` from where it was. Where the input can, the
   * shared text lands in place as one edit, from what the input shows.
   */
  const show = (field: TextInputRef, move: (position: number) => number) => {
    const selection = field.selectedTextRange;
    const before = field.text;
    const target = text.get();
    const splice =
      before === shown.current
        ? editBetween(before, target, undefined)
        : undefined;
    const start = selection === undefined ? 0 : move(selection.start);
    const end = selection === undefined ? 0 : move(selection.end);
    isShowing.current = true;
    try {
      const isInPlace =
        splice !== undefined &&
        selection !== undefined &&
        LoroIroh.replace(
          field,
          splice.index,
          splice.deleteCount,
          splice.text,
          start,
          end
        );
      // Otherwise, if the text changed, the keyboard typed the keys it was holding as it heard of the edit, which
      // waits for them to go out below.
      if (isInPlace || field.text === before) {
        shown.current = target;
        unshown.current = [];
      }
      if (!isInPlace && field.text === before) {
        if (before !== target) {
          field.setText(target);
        }
        const now = field.selectedTextRange;
        if (
          selection !== undefined &&
          (now?.start !== start || now.end !== end)
        ) {
          LoroIroh.select(field, start, end);
        }
      }
    } finally {
      isShowing.current = false;
    }
    // What the keyboard typed while the input was being given the shared text, which it reported then, goes out now.
    handleTextChanged({
      text: field.text,
      selectedTextRange: field.selectedTextRange,
      markedTextRange: field.markedTextRange,
    });
  };

  const send = (splice: Splice) => {
    isSending.current = true;
    try {
      return text.edit(splice.index, splice.deleteCount, splice.text);
    } finally {
      isSending.current = false;
    }
  };

  // Every edit but the input's own: another phone's, or one made in code on this phone.
  useSharedEffect(text, (edit) => {
    if (isSending.current) {
      return;
    }
    unshown.current = [...unshown.current, ...edit.splices];
    const field = input.current;
    if (field === null || field.markedTextRange !== undefined) {
      return;
    }
    const splices = unshown.current;
    show(field, (position) => moveThroughSplices(position, splices));
  });

  const handleTextChanged = (change: TextInputChange) => {
    if (isShowing.current) {
      return;
    }
    const field = input.current;
    const splices = unshown.current;
    const isMarking = change.markedTextRange !== undefined;
    if (field === null || (isMarking && splices.length > 0)) {
      return;
    }
    const typed = typedIn(change);
    const edit = editBetween(shown.current, typed.text, typed.cursor);
    if (edit === undefined && splices.length === 0) {
      return;
    }
    if (edit === undefined) {
      // The keyboard let go without changing the text, as it does when the cursor moves away.
      show(field, (position) => moveThroughSplices(position, splices));
      return;
    }
    const placed = placeThroughSplices(edit, splices);
    shown.current = typed.text;
    if (!send(placed)) {
      // The input and the shared text disagree, which shouldn't happen: the shared text wins, as an edit from
      // elsewhere that replaces what the input shows.
      unshown.current = [
        { index: 0, deleteCount: typed.text.length, text: text.get() },
      ];
      if (isMarking) {
        return;
      }
      show(field, (position) => Math.min(position, text.get().length));
      return;
    }
    if (splices.length === 0) {
      return;
    }
    show(field, (position) =>
      moveThroughTyping(position, edit, placed, splices)
    );
  };

  return (
    <TextInput
      {...props}
      ref={input}
      defaultValue={shown.current}
      onTextChanged={handleTextChanged}
    />
  );
};

export default SharedTextInput;
