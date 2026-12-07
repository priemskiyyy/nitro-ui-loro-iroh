import type React from "react";
import { useEffect } from "react";
import { useSharedEffect } from "nitro-ui-loro-iroh";
import {
  Keyboard,
  useKeyboardInset,
  useSafeAreaInsets,
  View,
} from "nitro-ui-renderer";

import Board from "components/Board";
import NoteEditor from "components/NoteEditor";
import StatusBar from "components/StatusBar";
import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";
import { COLORS } from "constants/COLORS";
import { echoProbes } from "utils/echoProbes";

const App: React.FunctionComponent = () => {
  const insets = useSafeAreaInsets();
  const keyboardInset = useKeyboardInset();

  useEffect(() => {
    BOARD_DOCUMENT.join();
    return BOARD_DOCUMENT.leave;
  }, []);

  useSharedEffect(BOARD_DOCUMENT.probes, echoProbes);

  // The note is multiline, so its return key starts a new line rather than closing the keyboard: a tap on the board
  // closes it.
  const handleBoardTap = () => {
    void Keyboard.dismiss();
  };

  return (
    <View
      layout={{
        flex: 1,
        gap: 12,
        paddingTop: insets.top + 8,
        paddingHorizontal: 16,
        paddingBottom: Math.max(insets.bottom, keyboardInset) + 12,
      }}
      style={{ background: COLORS.BACKGROUND }}
    >
      <StatusBar />
      <Board onTap={handleBoardTap} />
      <NoteEditor />
    </View>
  );
};

export default App;
