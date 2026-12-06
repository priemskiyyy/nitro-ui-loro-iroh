import {
  createSharedDocument,
  sharedMap,
  sharedText,
} from "nitro-ui-loro-iroh";

import { CARD } from "schemas/CARD";
import { PROBE } from "schemas/PROBE";

/** The document both phones edit: a note, cards by id, and the probes the measurement times. */
export const BOARD_DOCUMENT = createSharedDocument("board", {
  note: sharedText(),
  cards: sharedMap(CARD),
  probes: sharedMap(PROBE),
});
