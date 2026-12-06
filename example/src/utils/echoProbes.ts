import type { Edit } from "nitro-ui-loro-iroh";

import { BOARD_DOCUMENT } from "constants/BOARD_DOCUMENT";

/** Marks each probe another phone sent as echoed, as soon as it arrives, so that phone can time the round trip. */
export const echoProbes = ({ origin }: Edit) => {
  if (origin !== "REMOTE") {
    return;
  }
  const { probes, network } = BOARD_DOCUMENT;
  const ownId = network.get().id;
  for (const [key, probe] of Object.entries(probes.get())) {
    if (probe.sender === ownId || probe.isEchoed) {
      continue;
    }
    probes.item(key).set({ ...probe, isEchoed: true });
  }
};
