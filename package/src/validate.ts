import type { StandardSchema } from "./StandardSchema";

/**
 * `data` as `schema` reads it, or undefined if it fails. A schema that answers with a promise can't be used, since a
 * pull applies at once, before the next keystroke.
 *
 * @throws If the schema validates asynchronously.
 */
export const validate = <TValue>(
  schema: StandardSchema<TValue>,
  data: unknown
) => {
  const result = schema["~standard"].validate(data);
  if (result instanceof Promise) {
    throw new Error(
      `A shared map's schema has to validate at once, but ${schema["~standard"].vendor}'s returned a promise.`
    );
  }
  return result.issues === undefined ? result.value : undefined;
};
