import { useEffect, useEffectEvent } from "react";

import type { Observable } from "./Observable";

/**
 * Calls `onEdit` with each edit to a shared text, map or entry, and where it was made, without re-rendering: Reanimated's
 * `useAnimatedReaction`, for edits from other phones. `onEdit` sees the component's latest props and state.
 *
 * @example
 * ```tsx
 * useSharedEffect(board.cards, (edit) => {
 *   if (edit.origin === "REMOTE") {
 *     playTap();
 *   }
 * });
 * ```
 */
export const useSharedEffect = <TEdit>(
  observable: Observable<TEdit>,
  onEdit: (edit: TEdit) => void
) => {
  const handleEdit = useEffectEvent(onEdit);

  useEffect(
    () =>
      observable.observe((edit) => {
        handleEdit(edit);
      }),
    [observable]
  );
};
