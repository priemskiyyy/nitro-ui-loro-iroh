import type { Splice } from "./Splice";

/**
 * The one splice that turns `before` into `after`, as a text input reports an edit: the full text afterwards. Where
 * the edit could be in more than one place, as typing an `a` next to another `a`, the cursor after the edit tells
 * which. Never splits a surrogate pair, which Loro would refuse. Undefined if nothing changed.
 */
export const editBetween = (
  before: string,
  after: string,
  cursor: number | undefined
): Splice | undefined => {
  if (before === after) {
    return undefined;
  }
  const shortest = Math.min(before.length, after.length);
  let prefix = 0;
  while (prefix < shortest && before[prefix] === after[prefix]) {
    prefix += 1;
  }
  if (cursor !== undefined) {
    prefix = Math.min(
      prefix,
      Math.max(0, cursor - Math.max(0, after.length - before.length))
    );
  }
  if (isLowSurrogateAt(after, prefix)) {
    prefix -= 1;
  }
  let suffix = 0;
  while (
    suffix < shortest - prefix &&
    before[before.length - 1 - suffix] === after[after.length - 1 - suffix]
  ) {
    suffix += 1;
  }
  if (isLowSurrogateAt(after, after.length - suffix)) {
    suffix -= 1;
  }
  return {
    index: prefix,
    deleteCount: before.length - prefix - suffix,
    text: after.slice(prefix, after.length - suffix),
  };
};

const isLowSurrogateAt = (text: string, index: number): boolean => {
  const code = text.charCodeAt(index);
  return code >= 0xdc00 && code <= 0xdfff;
};
