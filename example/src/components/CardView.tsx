import type React from "react";
import { useRef } from "react";
import { useShared } from "nitro-ui-loro-iroh";
import {
  GestureRecognizerState,
  Text,
  View,
  type ViewRef,
} from "nitro-ui-renderer";

import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";
import { CARD_SIZE } from "constants/BOARD";
import { cardColor } from "constants/COLORS";
import { usePanGesture } from "hooks/usePanGesture";
import { percent } from "utils/percent";
import { topZ } from "utils/topZ";

type CardViewProps = {
  id: string;
  /** The board's free area, which the card's place is a share of. */
  track: React.RefObject<ViewRef | null>;
};

// Every step of a drag is an edit, so the other phone sees the card move under the finger, not jump where it's let
// go. The card reads its own entry, so a drag re-renders this card and no other.
const CardView: React.FunctionComponent<CardViewProps> = ({ id, track }) => {
  const item = BOARD_DOCUMENT.cards.item(id);
  const card = useShared(item);
  const start = useRef({ x: 0, y: 0 });
  const pan = usePanGesture((recognizer) => {
    const current = item.get();
    if (
      track.current === null ||
      current === undefined ||
      !MOVES_CARD[recognizer.state]
    ) {
      return;
    }
    const isPickedUp = recognizer.state === GestureRecognizerState.Began;
    if (isPickedUp) {
      start.current = { x: current.x, y: current.y };
    }
    const frame = track.current.getFrame();
    const translation = recognizer.translation(track.current);
    item.set({
      ...current,
      x: clamp(start.current.x + translation.x / Math.max(frame.width, 1)),
      y: clamp(start.current.y + translation.y / Math.max(frame.height, 1)),
      z: isPickedUp ? topZ(BOARD_DOCUMENT.cards.get()) + 1 : current.z,
    });
  });

  if (card === undefined) {
    return null;
  }

  return (
    <View
      layout={{
        position: "absolute",
        left: percent(card.x),
        top: percent(card.y),
        width: CARD_SIZE,
        height: CARD_SIZE,
        alignItems: "center",
        justifyContent: "center",
      }}
      style={{ background: cardColor(card.hue), cornerRadius: 18 }}
      gestureRecognizers={pan}
    >
      <Text fontSize={36}>{card.label}</Text>
    </View>
  );
};

// A quick flick can go from Began straight to Ended, so the card follows the finger in both as well as in Changed.
const MOVES_CARD = {
  [GestureRecognizerState.Possible]: false,
  [GestureRecognizerState.Began]: true,
  [GestureRecognizerState.Changed]: true,
  [GestureRecognizerState.Ended]: true,
  [GestureRecognizerState.Cancelled]: false,
  [GestureRecognizerState.Failed]: false,
} satisfies Record<GestureRecognizerState, boolean>;

const clamp = (share: number) => Math.min(1, Math.max(0, share));

export default CardView;
