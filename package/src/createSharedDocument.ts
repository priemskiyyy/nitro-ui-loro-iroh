import { assertUnreachable } from "./assertUnreachable";
import type { Change } from "./Change";
import { createMapStore } from "./createMapStore";
import { createObservable } from "./createObservable";
import { createTextStore } from "./createTextStore";
import { LoroIroh } from "./LoroIroh.nitro";
import type { NativeDocument } from "./NativeDocument.nitro";
import type { Network } from "./Network";
import type { NetworkStatus } from "./NetworkStatus";
import { parsePulled, type Pulled } from "./parsePulled";
import type { Definitions, SharedDocument } from "./SharedDocument";

const IDLE: Network = { id: "", port: 0, linkCount: 0, status: "IDLE" };

/** What a name may be: it goes into the Bonjour record and iroh's protocol name, and names the file it's saved in. */
const NAME = /^[A-Za-z0-9-]{1,63}$/;

/** A text's or a map's store, as the document drives them all alike. */
type Store = {
  handle: unknown;
  receive: (pulled: Pulled) => void;
  reset: () => void;
};

/**
 * A document of the texts and maps `definitions` names, which phones on the same network edit together, peer to
 * peer, with no account and no server. Phones share a document by its `name`: one named otherwise, in this app or
 * another, is a different document. Each phone saves its copy under the name, and picks it up again on `join`. It's
 * created apart from joining, so its handles can be passed around and rendered before any phone is found, and nothing
 * asks for the network until the app calls `join`.
 *
 * @example
 * ```ts
 * const board = createSharedDocument("board", {
 *   note: sharedText(),
 *   cards: sharedMap(z.object({ x: z.number(), y: z.number(), label: z.string() })),
 * });
 * board.join();
 * board.cards.add({ x: 0.5, y: 0.5, label: "🌵" });
 * ```
 *
 * @throws If `name` isn't 1 to 63 letters, digits and dashes, and from an edit before `join`, since the document
 * isn't open to take it.
 */
export const createSharedDocument = <TDefinitions extends Definitions>(
  name: string,
  definitions: TDefinitions
) => {
  if (!NAME.test(name)) {
    throw new Error(
      `A shared document's name needs 1 to 63 letters, digits and dashes, not "${name}".`
    );
  }
  let native: NativeDocument | null = null;
  let isOnline = true;
  const network = createObservable(IDLE);

  const getNative = () => {
    if (native === null) {
      throw new Error("Join the shared document before editing it.");
    }
    return native;
  };

  const stores = Object.entries(definitions).map(
    ([container, definition]): [string, Store] => {
      if (definition.kind === "TEXT") {
        const store = createTextStore(container, getNative);
        return [
          container,
          {
            handle: store.handle,
            receive: (pulled) => {
              store.receive(
                pulled.values[container],
                pulled.splices[container]
              );
            },
            reset: store.reset,
          },
        ];
      }
      if (definition.kind === "MAP") {
        const store = createMapStore(container, definition.schema, getNative);
        return [
          container,
          {
            handle: store.handle,
            receive: (pulled) => {
              store.receive(pulled.values[container]);
            },
            reset: store.reset,
          },
        ];
      }
      return assertUnreachable(definition);
    }
  );

  const pull = (opened: NativeDocument) => {
    const pulled = parsePulled(opened.pull());
    if (pulled === undefined) {
      return;
    }
    for (const [, store] of stores) {
      store.receive(pulled);
    }
  };

  const refreshNetwork = (opened: NativeDocument) => {
    const linkCount = opened.getLinkCount();
    network.set({
      id: opened.getId(),
      port: opened.getPort(),
      linkCount,
      status: statusOf(isOnline, linkCount),
    });
  };

  const join = () => {
    if (native !== null) {
      return;
    }
    const opened = LoroIroh.open(name, (change: Change) => {
      // A change can still be on its way to this thread when the document closes.
      if (native !== opened) {
        return;
      }
      if (change === "DOCUMENT") {
        pull(opened);
        return;
      }
      if (change === "LINKS") {
        refreshNetwork(opened);
        return;
      }
      assertUnreachable(change);
    });
    native = opened;
    opened.setOnline(isOnline);
    refreshNetwork(opened);
    pull(opened);
  };

  const leave = () => {
    if (native === null) {
      return;
    }
    native.close();
    native = null;
    for (const [, store] of stores) {
      store.reset();
    }
    network.set(IDLE);
  };

  const handles = Object.fromEntries(
    stores.map(([container, store]) => [container, store.handle])
  );

  // The handles were made from the definitions one by one, so TypeScript can't see they match the mapped type.
  // eslint-disable-next-line @typescript-eslint/consistent-type-assertions, @typescript-eslint/no-unsafe-type-assertion
  return {
    ...handles,
    join,
    leave,
    network: {
      ...network.observable,
      setOnline: (next: boolean) => {
        isOnline = next;
        if (native === null) {
          return;
        }
        native.setOnline(next);
        refreshNetwork(native);
      },
      addRemote: (id: string, addresses: string) =>
        getNative().addRemote(id, addresses),
    },
  } as SharedDocument<TDefinitions>;
};

const statusOf = (isOnline: boolean, linkCount: number): NetworkStatus => {
  if (!isOnline) {
    return "OFFLINE";
  }
  return linkCount > 0 ? "LINKED" : "SEARCHING";
};
