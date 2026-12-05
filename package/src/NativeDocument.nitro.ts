import { Android, type HybridObject, iOS } from "nitro-core";

/**
 * The native side of a shared document: a Rust peer that holds the document, advertised and found through the
 * system's service discovery and linked to other phones over iroh. `createSharedDocument` wraps it in typed handles;
 * this is the untyped layer under them, where texts and maps are named by string and map entries cross as JSON.
 */
@iOS({
  language: "swift",
  implementation: { className: "HybridNativeDocument" },
})
@Android({
  language: "kotlin",
  implementation: { className: "HybridNativeDocument" },
})
export declare class NativeDocument extends HybridObject {
  /** This phone's iroh endpoint id: the public key other phones dial it by. */
  getId(): string;

  /** The UDP port the peer listens on, over IPv4. */
  getPort(): number;

  /** How many phones this one has a direct link to now. */
  getLinkCount(): number;

  /**
   * Brings other phones' edits into this phone's copy of the document, and returns it as JSON:
   * `{ values, splices }`. `values` holds every root container by name, a text as a string and a map as an object of
   * entries, as other phones wrote them, so check them. `splices` holds, for each text that changed, the splices that
   * turn the text the last pull returned into this one, each `{ index, deleteCount, text }` in UTF-16 code units and
   * applying to the text the ones before it left, so a cursor can move with them.
   */
  pull(): string;

  /**
   * Deletes `deleteCount` UTF-16 code units of the text `name` at `index` and inserts `text` there, counting in the
   * text as the last pull left it, with this phone's edits since. Returns false, changing nothing, if the range runs
   * past the end or splits a character.
   */
  spliceText(
    name: string,
    index: number,
    deleteCount: number,
    text: string
  ): boolean;

  /** Adds `value`, JSON, to the map `name` under a new key no other phone makes, and returns the key. */
  addEntry(name: string, value: string): string;

  /**
   * Makes the entry `key` of the map `name` equal `value`, JSON. An object changes only the fields that differ, so
   * another phone's change to a field this one left alone survives. Returns false if the value isn't JSON.
   */
  setEntry(name: string, key: string, value: string): boolean;

  /** Deletes the entry `key` of the map `name`. Returns false if there's no such entry. */
  deleteEntry(name: string, key: string): boolean;

  /**
   * Closes every link and stops linking, as airplane mode would, or starts again. Edits go on meanwhile, and merge
   * when the phones link again. Simulators have no airplane mode, so this stands in for it there.
   */
  setOnline(isOnline: boolean): void;

  /**
   * Links to a phone that service discovery can't see, such as an emulator behind its own network: `id` is its
   * endpoint id and `addresses` its `ip:port` pairs, separated by commas. Returns false if either doesn't parse.
   */
  addRemote(id: string, addresses: string): boolean;

  /** Stops advertising and closes every link, telling the other phones at once. */
  close(): void;
}

export * from "#nitro/NativeDocument";
