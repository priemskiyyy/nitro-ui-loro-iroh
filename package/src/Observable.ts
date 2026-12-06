/**
 * Something that says what changed and where, unlike `ObservableValue`'s bare notifications: `observe` calls the
 * listener with each edit, until the returned stop is called.
 */
export type Observable<TEdit> = {
  observe: (listener: (edit: TEdit) => void) => () => void;
};
