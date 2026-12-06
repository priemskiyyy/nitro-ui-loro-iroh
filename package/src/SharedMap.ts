import type { Edit } from "./Edit";
import type { Observable } from "./Observable";
import type { ObservableValue } from "./ObservableValue";
import type { SharedItem } from "./SharedItem";

/**
 * Entries every phone with the document shares, by key, such as cards on a board. Each entry another phone wrote is
 * checked against the map's schema, and one that fails is left out.
 *
 * @example
 * ```ts
 * const id = board.cards.add({ x: 0.2, y: 0.4, z: 1, label: "🌵", hue: 120 });
 * ```
 */
export type SharedMap<TValue> = ObservableValue<Record<string, TValue>> &
  Observable<Edit> & {
    /** Adds an entry here and on every linked phone, and returns its key, which no other phone makes. */
    add: (value: TValue) => string;
    /** The entry `key`, the same object each time, so React keeps one subscription to it. */
    item: (key: string) => SharedItem<TValue>;
  };
