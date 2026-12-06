import type { z } from "zod";

import type { CARD } from "schemas/CARD";

/** A card on the board, as every phone holds it. */
export type Card = z.infer<typeof CARD>;
