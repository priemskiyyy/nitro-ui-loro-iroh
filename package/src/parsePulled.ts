import { z } from "zod";

// What a pull returns comes from other phones' edits, so it's checked here, at the boundary, before anything uses it.
// Each map entry is checked later, against its map's own schema, so one a phone wrote wrong doesn't hide the rest.
const SPLICE = z.object({
  index: z.int().nonnegative(),
  deleteCount: z.int().nonnegative(),
  text: z.string(),
});

const PULLED = z.object({
  values: z.record(z.string(), z.unknown()),
  splices: z.record(z.string(), z.array(SPLICE)),
});

export type Pulled = z.infer<typeof PULLED>;

/** A pull's JSON, checked, or undefined if it isn't what the native side promises, which then changes nothing. */
export const parsePulled = (json: string): Pulled | undefined => {
  const result = PULLED.safeParse(parseJson(json));
  return result.success ? result.data : undefined;
};

const parseJson = (json: string): unknown => {
  try {
    return JSON.parse(json);
  } catch {
    return undefined;
  }
};
