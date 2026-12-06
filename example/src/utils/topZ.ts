import type { Card } from "types/Card";

/** The z of the card on top, or 0 with none, so a card raised to one more goes above every other. */
export const topZ = (cards: Record<string, Card>) =>
  Math.max(0, ...Object.values(cards).map((card) => card.z));
