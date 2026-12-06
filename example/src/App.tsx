import type React from "react";
import { useEffect } from "react";
import { useSharedEffect } from "nitro-ui-loro-iroh";
import { useKeyboardInset, useSafeAreaInsets, View } from "nitro-ui-renderer";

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
      <Board />
      <NoteEditor />
    </View>
  );
};

export default App;
