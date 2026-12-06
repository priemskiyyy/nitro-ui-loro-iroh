import type { MapDefinition, TextDefinition } from "./Definition";
import type { Json } from "./Json";
import type { StandardSchema } from "./StandardSchema";

/**
 * A text for `createSharedDocument`, such as a note.
 *
 * @example
 * ```ts
 * const board = createSharedDocument("board", { note: sharedText() });
 * ```
 */
export const sharedText = (): TextDefinition => ({ kind: "TEXT" });

/**
 * A map for `createSharedDocument`, such as cards on a board by id. Every entry another phone wrote goes through
 * `schema`, a zod schema or any other Standard Schema, and one that fails is left out, since an older or a broken app
 * may have written it.
 *
 * @example
 * ```ts
 * const board = createSharedDocument("board", { cards: sharedMap(z.object({ x: z.number(), y: z.number() })) });
 * ```
 */
export const sharedMap = <TValue extends Json>(
  schema: StandardSchema<TValue>
): MapDefinition<TValue> => ({ kind: "MAP", schema });
