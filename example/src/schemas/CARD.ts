import { z } from "zod";

// Cards come from other phones, so each one is checked before the board shows it. A place is a share of the board's
// free width and height, so a card sits in the same place on screens of different sizes.
export const CARD = z.object({
  x: z.number().min(0).max(1),
  y: z.number().min(0).max(1),
  z: z.number(),
  label: z.string().max(16),
  hue: z.number(),
});
