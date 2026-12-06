export const COLORS = {
  BACKGROUND: "#f4f1ea",
  PAPER: "#fffdf8",
  INK: "#23201b",
  INK_SOFT: "#7a7368",
  LINE: "#e4ded2",
  LINKED: "#2f9e6b",
  APART: "#c9772b",
  WHITE: "#ffffff",
};

/** A card's colour from its hue: soft, so the label on it reads. */
export const cardColor = (hue: number): string =>
  `hsl(${String(Math.round(hue) % 360)}, 70%, 82%)`;
