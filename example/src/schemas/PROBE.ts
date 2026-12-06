import { z } from "zod";

// A timing probe: one phone adds it, another marks it echoed as soon as it arrives, and the first times the round trip.
export const PROBE = z.object({
  sender: z.string(),
  isEchoed: z.boolean(),
});
