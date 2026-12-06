import type { Definition, MapDefinition } from "./Definition";
import type { Json } from "./Json";
import type { SharedMap } from "./SharedMap";
import type { SharedNetwork } from "./SharedNetwork";
import type { SharedText } from "./SharedText";

/** What a document is made of: texts and maps by name, none named as the document's own members are. */
export type Definitions = Record<string, Definition> & {
  join?: never;
  leave?: never;
  network?: never;
};

type HandleOf<TDefinition extends Definition> =
  TDefinition extends MapDefinition<infer TValue extends Json>
    ? SharedMap<TValue>
    : SharedText;

/**
 * A document that phones on the same network edit together, peer to peer: a handle for each text and map its
 * definitions name, and its place on the network. Nothing touches the network until `join`.
 */
export type SharedDocument<TDefinitions extends Definitions> = {
  [TName in keyof TDefinitions]: HandleOf<TDefinitions[TName]>;
} & {
  /**
   * Opens the document as this phone last saved it, and shares it on the local network, unless it's open already:
   * phones with a document of the same name open find each other through Bonjour on iOS and network service discovery
   * on Android, and link directly over iroh, with no relay and no server. On iOS, the first time asks for the local
   * network.
   */
  join: () => void;
  /**
   * Saves the document, closes every link and tells the other phones at once. Joining again picks up from what was
   * saved, and catches up on what the other phones wrote meanwhile.
   */
  leave: () => void;
  network: SharedNetwork;
};
