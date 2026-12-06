import type { Edit } from "./Edit";
import type { Observable } from "./Observable";
import type { ObservableValue } from "./ObservableValue";

/**
 * One entry of a shared map: Reanimated's shared value, shared between phones instead of threads. It reads undefined
 * while there's no such entry, or while another phone's value for it fails the map's schema.
 *
 * @example
 * ```ts
 * board.cards.item(id).update((card) => ({ ...card, x: 0.5 }));
 * ```
 */
export type SharedItem<TValue> = ObservableValue<TValue | undefined> &
  Observable<Edit> & {
    /**
     * Sets the entry here and on every linked phone. An object sets only the fields that differ, so another phone's
     * change to a field this one left alone survives.
     */
    set: (value: TValue) => void;
    /** Sets the entry to what `updater` makes of it, unless there's no such entry. */
    update: (updater: (value: TValue) => TValue) => void;
    /** Deletes the entry here and on every linked phone. */
    delete: () => void;
  };
