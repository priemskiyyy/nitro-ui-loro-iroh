import type React from "react";
import { useRef } from "react";
import { useShared } from "nitro-ui-loro-iroh";
import { View, type ViewRef } from "nitro-ui-renderer";

import AddCardButton from "components/AddCardButton";
import CardView from "components/CardView";
import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";
import { CARD_LABELS, CARD_SIZE } from "constants/BOARD";
import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";
import { topZ } from "utils/topZ";

type BoardProps = {
  /** A tap on the board that a card or the add button doesn't take. */
  onTap: () => void;
};

// Cards sit in a track a card smaller than the board, so a card at 100% still fits, whatever the screen's size.
const Board: React.FunctionComponent<BoardProps> = ({ onTap }) => {
  const cards = useShared(BOARD_DOCUMENT.cards);
  const track = useRef<ViewRef>(null);
  const tap = useTapGesture(onTap);
  // Drawn bottom to top, so the card with the highest z is on top.
  const ids = Object.keys(cards).toSorted(
    (first, second) => (cards[first]?.z ?? 0) - (cards[second]?.z ?? 0)
  );

  // New cards take the next label in turn, a little apart from the last, so a few taps fan them out.
  const handleAdd = () => {
    const count = ids.length;
    const next = CARD_LABELS[count % CARD_LABELS.length] ?? {
      label: "🌵",
      hue: 120,
    };
    BOARD_DOCUMENT.cards.add({
      x: ((count * 0.27) % 1) * 0.9,
      y: ((count * 0.41) % 1) * 0.9,
      z: topZ(cards) + 1,
      label: next.label,
      hue: next.hue,
    });
  };

  return (
    <View
      layout={{ flex: 1, borderWidth: 1 }}
      style={{
        background: COLORS.PAPER,
        cornerRadius: 24,
        borderColor: COLORS.LINE,
      }}
      gestureRecognizers={tap}
    >
      <View
        ref={track}
        layout={{
          position: "absolute",
          top: 12,
          left: 12,
          right: 12 + CARD_SIZE,
          bottom: 12 + CARD_SIZE,
        }}
      >
        {ids.map((id) => (
          <CardView key={id} id={id} track={track} />
        ))}
      </View>
      <AddCardButton onPress={handleAdd} />
    </View>
  );
};

export default Board;
