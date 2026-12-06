/**
 * Where a document stands on the network: not joined yet, kept off it as airplane mode would, looking for other
 * phones, or linked to at least one.
 */
export type NetworkStatus = "IDLE" | "OFFLINE" | "SEARCHING" | "LINKED";
