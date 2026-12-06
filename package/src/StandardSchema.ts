// Inlined rather than depended on, as Silo does: any Standard Schema library's schemas fit, zod's among them. A
// failure's issues are only told apart from a success here, never read, so any object will do for them.
type StandardSchemaResult<TValue> =
  { value: TValue; issues?: undefined } | { issues: object };

/**
 * The part of the Standard Schema v1 contract a map reads: a validator that answers with the value or with issues.
 * Zod, Valibot and ArkType all implement it. It has to answer at once, not with a promise.
 *
 * @example
 * ```ts
 * const cards = sharedMap(z.object({ x: z.number(), y: z.number() }));
 * ```
 */
export type StandardSchema<TValue> = {
  "~standard": {
    version: 1;
    vendor: string;
    validate: (
      value: unknown
    ) => StandardSchemaResult<TValue> | Promise<StandardSchemaResult<TValue>>;
  };
};
