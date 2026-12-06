import { createRef, type RefObject } from "react";
import {
  afterEach,
  describe,
  expect,
  it,
  render,
  waitFor,
} from "nitro-ui-harness";
import {
  createSharedDocument,
  type Definitions,
  LoroIroh,
  SharedTextInput,
  sharedMap,
  sharedText,
} from "nitro-ui-loro-iroh";
import type { TextInputRef } from "nitro-ui-renderer";
import { z } from "zod";

import { CARD } from "schemas/CARD";

// The documents a test opens find each other through service discovery and link over iroh, as two phones would.

/** How long two documents in this app take to find each other, link and catch up, at most, in milliseconds. */
const LINK_TIMEOUT = 10_000;

/** How long a test that links documents may take, in milliseconds. */
const LINKING_TEST_TIMEOUT = 25_000;

const NOTE = { note: sharedText() };

/** A card's shape, loosely: what a phone with an older or a broken app might write. */
const LOOSE_CARD = z.object({ label: z.string() });

const CACTUS = { x: 0.5, y: 0.5, z: 1, label: "🌵", hue: 120 };

/** Sets this run's documents apart from the ones earlier runs saved, and from the demo's. */
const RUN = Date.now().toString(36);

let namedCount = 0;

/** A name no other document has, so that a test's documents link to each other and to nothing else. */
const freshName = () => {
  namedCount += 1;
  return `test-${RUN}-${namedCount.toString()}`;
};

/** The documents a test joined, left after it, even if it failed. */
let joined: { leave: () => void }[] = [];

afterEach(() => {
  for (const document of joined) {
    document.leave();
  }
  joined = [];
});

const join = <TDefinitions extends Definitions>(
  name: string,
  definitions: TDefinitions
) => {
  const document = createSharedDocument(name, definitions);
  document.join();
  joined.push(document);
  return document;
};

const fieldOf = (ref: RefObject<TextInputRef | null>) => {
  if (ref.current === null) {
    throw new Error("The text input didn't render.");
  }
  return ref.current;
};

describe("createSharedDocument", () => {
  it(
    "links two documents on the same network",
    async () => {
      const name = freshName();
      const first = join(name, NOTE);
      const second = join(name, NOTE);

      await waitFor(
        () => {
          expect(first.network.get().status).toBe("LINKED");
          expect(second.network.get().status).toBe("LINKED");
        },
        { timeout: LINK_TIMEOUT }
      );
    },
    LINKING_TEST_TIMEOUT
  );

  it(
    "brings a text edit from one document to the other",
    async () => {
      const name = freshName();
      const first = join(name, NOTE);
      const second = join(name, NOTE);

      first.note.edit(0, 0, "Hello 👋");

      await waitFor(
        () => {
          expect(second.note.get()).toBe("Hello 👋");
        },
        { timeout: LINK_TIMEOUT }
      );
    },
    LINKING_TEST_TIMEOUT
  );

  it(
    "drops an entry another phone wrote that doesn't match the schema, and keeps the rest",
    async () => {
      const name = freshName();
      const loose = join(name, { cards: sharedMap(LOOSE_CARD) });
      const strict = join(name, { cards: sharedMap(CARD) });

      const cactus = loose.cards.add(CACTUS);
      loose.cards.add({ label: "not a card" });

      await waitFor(
        () => {
          expect(Object.keys(strict.cards.get())).toEqual([cactus]);
        },
        { timeout: LINK_TIMEOUT }
      );
    },
    LINKING_TEST_TIMEOUT
  );

  it("refuses a name that wouldn't fit a Bonjour record", () => {
    expect(() => createSharedDocument("two words", NOTE)).toThrow();
  });

  it("picks up what it saved when it joins again, with no other phone around", () => {
    const name = freshName();
    const first = join(name, NOTE);
    first.note.edit(0, 0, "kept 🌵");
    first.leave();

    const second = join(name, NOTE);

    expect(second.note.get()).toBe("kept 🌵");
  });

  it(
    "merges what two documents wrote while one was offline, once it's back",
    async () => {
      const name = freshName();
      const first = join(name, NOTE);
      const second = join(name, NOTE);
      first.note.edit(0, 0, "shared");
      await waitFor(
        () => {
          expect(second.note.get()).toBe("shared");
        },
        { timeout: LINK_TIMEOUT }
      );

      first.network.setOnline(false);
      first.note.edit(6, 0, " first");
      second.note.edit(0, 0, "second ");
      expect(first.note.get()).toBe("shared first");
      first.network.setOnline(true);

      await waitFor(
        () => {
          expect(first.note.get()).toBe("second shared first");
          expect(second.note.get()).toBe("second shared first");
        },
        { timeout: LINK_TIMEOUT }
      );
    },
    LINKING_TEST_TIMEOUT
  );
});

describe("SharedTextInput", () => {
  it("shows an edit made in code, not only what's typed into it", async () => {
    const document = join(freshName(), NOTE);
    const ref = createRef<TextInputRef>();
    await render(<SharedTextInput ref={ref} text={document.note} />);

    document.note.edit(0, 0, "Hello");

    await waitFor(() => {
      expect(fieldOf(ref).text).toBe("Hello");
    });
  });

  it(
    "keeps the cursor by the character it was by when another phone types before it",
    async () => {
      const name = freshName();
      const first = join(name, NOTE);
      const second = join(name, NOTE);
      const ref = createRef<TextInputRef>();
      await render(<SharedTextInput ref={ref} text={second.note} />);
      first.note.edit(0, 0, "world");
      await waitFor(
        () => {
          expect(fieldOf(ref).text).toBe("world");
        },
        { timeout: LINK_TIMEOUT }
      );
      LoroIroh.select(fieldOf(ref), 5, 5);

      first.note.edit(0, 0, "hello ");

      await waitFor(
        () => {
          expect(fieldOf(ref).text).toBe("hello world");
          expect(fieldOf(ref).selectedTextRange).toEqual({
            start: 11,
            end: 11,
          });
        },
        { timeout: LINK_TIMEOUT }
      );
    },
    LINKING_TEST_TIMEOUT
  );
});
