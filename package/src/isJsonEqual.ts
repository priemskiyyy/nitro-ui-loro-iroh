/**
 * Whether two JSON values are the same, whatever order their objects' keys come in: Loro's maps don't keep one, so
 * the same entry can come back from two pulls with its fields in a different order.
 */
export const isJsonEqual = (first: unknown, second: unknown): boolean => {
  if (Object.is(first, second)) {
    return true;
  }
  if (Array.isArray(first)) {
    return (
      Array.isArray(second) &&
      first.length === second.length &&
      first.every((item, index) => isJsonEqual(item, second[index]))
    );
  }
  if (!isObject(first) || !isObject(second) || Array.isArray(second)) {
    return false;
  }
  const keys = Object.keys(first);
  return (
    keys.length === Object.keys(second).length &&
    keys.every(
      (key) =>
        Object.hasOwn(second, key) && isJsonEqual(first[key], second[key])
    )
  );
};

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null;
