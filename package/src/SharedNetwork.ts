import type { Network } from "./Network";
import type { ObservableValue } from "./ObservableValue";

/** A document's place on the network, and the switches for it. */
export type SharedNetwork = ObservableValue<Network> & {
  /**
   * Closes every link and stops linking, as airplane mode would, or starts again. Edits go on meanwhile, and merge
   * when the phones link again. Simulators have no airplane mode, so this stands in for it there.
   */
  setOnline: (isOnline: boolean) => void;
  /**
   * Links to a phone that service discovery can't see, such as an emulator behind its own network: `id` is its
   * endpoint id and `addresses` its `ip:port` pairs, separated by commas. Returns false if either doesn't parse.
   */
  addRemote: (id: string, addresses: string) => boolean;
};
