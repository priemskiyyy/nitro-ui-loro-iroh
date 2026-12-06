import { createEmitter } from "./createEmitter";
import { createObservable } from "./createObservable";
import type { Edit } from "./Edit";
import { isJsonEqual } from "./isJsonEqual";
import type { Json } from "./Json";
import type { NativeDocument } from "./NativeDocument.nitro";
import type { Origin } from "./Origin";
import type { SharedItem } from "./SharedItem";
import type { SharedMap } from "./SharedMap";
import type { StandardSchema } from "./StandardSchema";
import { validate } from "./validate";

/** One entry's listeners: bare ones for snapshots, and ones told about each edit. */
type ItemListeners = {
  listeners: Set<() => void>;
  observers: Set<(edit: Edit) => void>;
};

/**
 * The map `name`: its handle, and how the document hands it what a pull brought or empties it on leaving. Entries
 * keep their object until they change, so an entry's listeners hear only about edits to it.
 */
export const createMapStore = <TValue extends Json>(
  name: string,
  schema: StandardSchema<TValue>,
  getNative: () => NativeDocument
) => {
  const entries = createObservable<Record<string, TValue>>({});
  const edits = createEmitter<Edit>();
  /** Each entry as it was last written, before the schema read it, to tell whether a pull changed it. */
  const written = new Map<string, unknown>();
  const itemListeners = new Map<string, ItemListeners>();
  const items = new Map<string, SharedItem<TValue>>();

  const listenersOf = (key: string) => {
    const existing = itemListeners.get(key);
    if (existing !== undefined) {
      return existing;
    }
    const created: ItemListeners = {
      listeners: new Set(),
      observers: new Set(),
    };
    itemListeners.set(key, created);
    return created;
  };

  const commit = (
    next: Record<string, TValue>,
    changedKeys: string[],
    origin: Origin
  ) => {
    entries.set(next);
    edits.emit({ origin });
    for (const key of changedKeys) {
      const { listeners, observers } = listenersOf(key);
      for (const listener of [...listeners]) {
        listener();
      }
      for (const observer of [...observers]) {
        observer({ origin });
      }
    }
  };

  /** Puts a local edit into the snapshot, after the native side took it. */
  const writeLocally = (key: string, value: TValue | undefined) => {
    const others = Object.entries(entries.observable.get()).filter(
      ([otherKey]) => otherKey !== key
    );
    if (value === undefined) {
      written.delete(key);
      commit(Object.fromEntries(others), [key], "LOCAL");
      return;
    }
    written.set(key, value);
    commit({ ...Object.fromEntries(others), [key]: value }, [key], "LOCAL");
  };

  const itemOf = (key: string): SharedItem<TValue> => {
    const existing = items.get(key);
    if (existing !== undefined) {
      return existing;
    }
    const { listeners, observers } = listenersOf(key);
    const item: SharedItem<TValue> = {
      get: () => entries.observable.get()[key],
      subscribe: (listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
      observe: (observer) => {
        observers.add(observer);
        return () => {
          observers.delete(observer);
        };
      },
      set: (value) => {
        if (!getNative().setEntry(name, key, JSON.stringify(value))) {
          throw new Error(`The map ${name} refused the entry ${key}.`);
        }
        writeLocally(key, value);
      },
      update: (updater) => {
        const current = item.get();
        if (current === undefined) {
          return;
        }
        item.set(updater(current));
      },
      delete: () => {
        if (getNative().deleteEntry(name, key)) {
          writeLocally(key, undefined);
        }
      },
    };
    items.set(key, item);
    return item;
  };

  const handle: SharedMap<TValue> = {
    get: entries.observable.get,
    subscribe: entries.observable.subscribe,
    observe: edits.observable.observe,
    add: (value) => {
      const key = getNative().addEntry(name, JSON.stringify(value));
      if (key === "") {
        throw new Error(`The map ${name} refused a new entry.`);
      }
      writeLocally(key, value);
      return key;
    },
    item: itemOf,
  };

  /** Takes the map a pull brought, keeping each entry that didn't change, and leaving out each that fails the schema. */
  const receive = (value: unknown) => {
    const raw = isRecord(value) ? value : {};
    const current = entries.observable.get();
    const next: Record<string, TValue> = {};
    const changedKeys: string[] = [];
    for (const [key, data] of Object.entries(raw)) {
      const previous = current[key];
      if (previous !== undefined && isJsonEqual(written.get(key), data)) {
        next[key] = previous;
        continue;
      }
      written.set(key, data);
      const parsed = validate(schema, data);
      if (parsed !== undefined) {
        next[key] = parsed;
        changedKeys.push(key);
      }
    }
    for (const key of Object.keys(current)) {
      if (!Object.hasOwn(next, key) && !changedKeys.includes(key)) {
        changedKeys.push(key);
        written.delete(key);
      }
    }
    if (changedKeys.length === 0) {
      return;
    }
    commit(next, changedKeys, "REMOTE");
  };

  const reset = () => {
    receive({});
  };

  return { handle, receive, reset };
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);
