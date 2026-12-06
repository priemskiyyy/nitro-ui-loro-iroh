import type { Json } from "./Json";
import type { StandardSchema } from "./StandardSchema";

/** A text in a document's definitions, from `sharedText`. */
export type TextDefinition = { kind: "TEXT" };

/** A map in a document's definitions, from `sharedMap`, with the schema every entry another phone wrote must pass. */
export type MapDefinition<TValue extends Json> = {
  kind: "MAP";
  schema: StandardSchema<TValue>;
};

export type Definition = TextDefinition | MapDefinition<Json>;
