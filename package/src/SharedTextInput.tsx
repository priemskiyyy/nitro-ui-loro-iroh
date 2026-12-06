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
import type { SharedText } from "./SharedText";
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
 * A text input bound to a shared text: what's typed goes to every linked phone, and what they type lands here with
 * the cursor kept by the character it was by. It's uncontrolled, so typing never waits on a render. Text the keyboard
 * is still composing is sent once it's confirmed.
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
  // The text as the input showed it after the last edit, which the next one the input reports is measured against.
  const shown = useRef(text.get());

  useSharedEffect(text, (edit) => {
    // The input's own edits are on screen already. Any other, from another phone or from code in this app, isn't.
    if (text.get() === shown.current) {
      return;
    }
    shown.current = text.get();
    const field = input.current;
    if (field === null) {
      return;
    }
    const selection = field.selectedTextRange;
    field.setText(shown.current);
    if (selection === undefined) {
      return;
    }
    LoroIroh.select(
      field,
      moveThroughSplices(selection.start, edit.splices),
      moveThroughSplices(selection.end, edit.splices)
    );
  });

  const handleTextChanged = (change: TextInputChange) => {
    if (change.markedTextRange !== undefined) {
      return;
    }
    const edit = editBetween(
      shown.current,
      change.text,
      change.selectedTextRange?.end
    );
    if (edit === undefined) {
      return;
    }
    shown.current = change.text;
    if (text.edit(edit.index, edit.deleteCount, edit.text)) {
      return;
    }
    // The input and the document disagree, which shouldn't happen: the document wins.
    shown.current = text.get();
    input.current?.setText(shown.current);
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
