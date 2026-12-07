import { moveThroughSplices } from "./moveThroughSplices";
import type { Splice } from "./Splice";

/**
 * Where a position in a text input ends up in the shared text, once `typed`, what was typed into the input, went out as
 * `placed`, placed past `unshown`, the edits from elsewhere the input hadn't shown. A position in what was typed keeps
 * its place in it; one before or after it moves through the edits from elsewhere.
 */
export const moveThroughTyping = (
  position: number,
  typed: Splice,
  placed: Splice,
  unshown: Splice[]
): number => {
  if (position <= typed.index) {
    return moveThroughSplices(position, unshown);
  }
  if (position < typed.index + typed.text.length) {
    return placed.index + position - typed.index;
  }
  const beforeTyping = position - typed.text.length + typed.deleteCount;
  return (
    moveThroughSplices(beforeTyping, unshown) +
    placed.text.length -
    placed.deleteCount
  );
};
