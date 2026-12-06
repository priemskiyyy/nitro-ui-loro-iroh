import { useEffect, useState } from "react";
import { PanGestureRecognizer } from "nitro-ui-renderer";

/** A recognizer for a view's `gestureRecognizers` that calls `onPan` with itself as the pan changes state. */
export const usePanGesture = (
  onPan: (recognizer: PanGestureRecognizer) => void
): PanGestureRecognizer[] => {
  // One array for the component's life: NitroUI attaches the recognizers again whenever the array is a new one,
  // which cancels a pan in progress, and every step of a drag renders the card.
  const [recognizers] = useState(() => [new PanGestureRecognizer()]);

  useEffect(() => {
    for (const recognizer of recognizers) {
      recognizer.onPan = (pan) => {
        onPan(pan);
      };
    }
  });

  return recognizers;
};
