import {
  createSharedDocument,
  sharedMap,
  sharedText,
} from "nitro-ui-loro-iroh";

import { CARD } from "schemas/CARD";

/** The document both phones edit: a note, and cards by id. */
export const BOARD_DOCUMENT = createSharedDocument({
  note: sharedText(),
  cards: sharedMap(CARD),
});
