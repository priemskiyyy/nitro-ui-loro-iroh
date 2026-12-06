import type React from "react";
import { SharedTextInput } from "nitro-ui-loro-iroh";

import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";
import { COLORS } from "constants/COLORS";

const NoteEditor: React.FunctionComponent = () => (
  <SharedTextInput
    text={BOARD_DOCUMENT.note}
    multiline
    placeholder="A note you both write…"
    layout={{ height: 160, padding: 14, borderWidth: 1 }}
    style={{
      background: COLORS.PAPER,
      cornerRadius: 20,
      borderColor: COLORS.LINE,
    }}
  />
);

export default NoteEditor;
