# nitro-ui-loro-iroh

Phones on the same Wi-Fi edit one document together, with no server and no account: texts and maps in a [Loro](https://loro.dev) document, linked phone to phone over [iroh](https://iroh.computer), for [NitroUI](https://nitro-ui.com) apps on iOS and Android. Each phone keeps the whole document, so one offline goes on editing and merges when it's back.

> [!WARNING]
> An experiment, not meant for apps in production. It's for NitroUI 0.3 on iOS and Android, and NitroUI itself is in alpha. Anyone on the same network who knows a document's name can join it.

## Using it

It isn't on npm, as it's an experiment. Pack it from [the repo](https://github.com/priemskiyyy/nitro-ui-loro-iroh) with `npm pack` in `package/`, which builds the Rust library for iOS and Android first, then add the tarball to an app with `pnpm add <path to the tarball>`.

Then run `nitro-ui prepare` (an app made with `create-nitro-ui` runs it on `pnpm install`) and rebuild the app. On iOS, list `_loroiroh._udp` in the app's `NSBonjourServices` and add an `NSLocalNetworkUsageDescription`. The tarball carries the Rust library built for iOS 16 and later, on devices and on simulators on Apple silicon and Intel Macs, and for Android 8 and later, on arm64 phones and emulators and on x86_64 emulators, so the app itself needs no Rust.

```tsx
import {
  createSharedDocument,
  SharedTextInput,
  sharedMap,
  sharedText,
  useShared,
} from "nitro-ui-loro-iroh";
import { z } from "zod";

const board = createSharedDocument("board", {
  note: sharedText(),
  cards: sharedMap(
    z.object({ x: z.number(), y: z.number(), label: z.string() })
  ),
});
board.join(); // opens what this phone saved, and links to phones nearby with the same document

const id = board.cards.add({ x: 0.5, y: 0.5, label: "🌵" });
const card = useShared(board.cards.item(id)); // re-renders for edits to this card, from any phone

<SharedTextInput text={board.note} multiline />; // typed on two phones at once, cursor kept
```

The [repository](https://github.com/priemskiyyy/nitro-ui-loro-iroh) has the whole API, how it works, measured numbers, and a demo app with a board and a note to edit together.

## License

MIT. The prebuilt libraries link Loro, iroh and the crates they use, under the licences in `THIRD-PARTY-NOTICES.md`.
