import { useSyncExternalStore } from "react";

import type { ObservableValue } from "./ObservableValue";

/**
 * A shared text's, map's, entry's or network's value, re-rendering when it changes, on this phone or another. An
 * entry re-renders only for edits to it, not to the rest of its map.
 *
 * @example
 * ```tsx
 * const card = useShared(board.cards.item(id));
 *
 * return card === undefined ? null : <Text>{card.label}</Text>;
 * ```
 */
export const useShared = <TValue>(value: ObservableValue<TValue>) =>
  useSyncExternalStore(value.subscribe, value.get);
