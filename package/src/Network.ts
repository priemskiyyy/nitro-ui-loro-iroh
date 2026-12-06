import type { NetworkStatus } from "./NetworkStatus";

/** A document's place on the network: this phone's id there, the port it listens on, and its links. */
export type Network = {
  /** This phone's iroh endpoint id, the public key other phones dial it by, or "" before joining. */
  id: string;
  /** The UDP port this phone listens on over IPv4, or 0 before joining. */
  port: number;
  /** How many phones this one has a direct link to now. */
  linkCount: number;
  status: NetworkStatus;
};
