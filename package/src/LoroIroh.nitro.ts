import { Android, type HybridObject, iOS } from "nitro-core";
import type { TextInput } from "nitro-ui-renderer/hybrids";

import type { Change } from "./Change";
import type { NativeDocument } from "./NativeDocument.nitro";

/** Opens documents that phones on the same network edit together, peer to peer. */
@iOS({ language: "swift", implementation: { className: "HybridLoroIroh" } })
@Android({
  language: "kotlin",
  implementation: { className: "HybridLoroIroh" },
})
export declare class LoroIroh extends HybridObject {
  /**
   * Opens the document `name`, as this phone last saved it, and shares it on the local network. Use
   * `createSharedDocument`, which wraps this in typed handles. Phones with a document of the same name open find each
   * other through the system's own service discovery, Bonjour on iOS and network service discovery on Android, and
   * link directly over iroh, with no relay and no server. `onChange` is called on the JavaScript thread when another
   * phone's edit changes the document, and when a link comes up or goes down.
   */
  static open(name: string, onChange: (change: Change) => void): NativeDocument;

  /**
   * Selects from `start` to `end`, in UTF-16 code units, in a text input: where its cursor belongs after another
   * phone's edit lands before it. NitroUI's `setText` keeps the cursor's offset, not its place in the text.
   */
  static select(input: TextInput, start: number, end: number): void;
}

export * from "#nitro/LoroIroh";
