import type { Origin } from "./Origin";
import type { Splice } from "./Splice";

/**
 * An edit to a text, where it was made, and the splices that made it, in order: each applies to the text the ones
 * before it left, so a cursor can move through them.
 */
export type TextEdit = { origin: Origin; splices: Splice[] };
