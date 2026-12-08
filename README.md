# nitro-ui-loro-iroh

Two phones on the same Wi-Fi edit one document together: a board of cards you drag around and a note you both type into. There's no server, no account and no login. The phones find each other on the local network and link directly, and each keeps the whole document, so one in airplane mode goes on editing and merges when it's back, with nothing lost and nothing twice. The document is [Loro](https://loro.dev), a Rust CRDT; the link is [iroh](https://iroh.computer), Rust peer-to-peer over QUIC; the views are [NitroUI](https://nitro-ui.com)'s, native on iOS and Android.

> [!WARNING]
> An experiment, not meant for apps in production. It's for NitroUI 0.3 on iOS and Android, and NitroUI itself is in alpha. Anyone on the same network who knows a document's name can join it: there's no access control.

## Using it

It isn't on npm, as it's an experiment. To try it in an app, pack it from this repo, which builds the Rust library for iOS and Android first and needs the tools under [Build and test](#build-and-test), then add the tarball:

```sh
git clone https://github.com/priemskiyyy/nitro-ui-loro-iroh
cd nitro-ui-loro-iroh/package && npm pack
cd <your app> && pnpm add <path to>/nitro-ui-loro-iroh/package/nitro-ui-loro-iroh-0.1.0.tgz
```

Then run `nitro-ui prepare` (an app made with `create-nitro-ui` runs it on `pnpm install`) and rebuild the app. On iOS, the app's Info.plist lists `_loroiroh._udp` among its `NSBonjourServices` and has an `NSLocalNetworkUsageDescription`; on Android it needs the `INTERNET` permission, and nothing for discovery.

```tsx
import {
  createSharedDocument,
  SharedTextInput,
  sharedMap,
  sharedText,
  useShared,
  useSharedEffect,
} from "nitro-ui-loro-iroh";
import { z } from "zod";

// Phones share a document by its name: 1 to 63 letters, digits and dashes.
const board = createSharedDocument("board", {
  note: sharedText(),
  cards: sharedMap(
    z.object({ x: z.number(), y: z.number(), label: z.string() })
  ),
});

board.join(); // opens what this phone saved last time, and starts looking for phones nearby
board.leave(); // saves, closes every link and tells the other phones at once

const id = board.cards.add({ x: 0.5, y: 0.5, label: "🌵" }); // here and on every linked phone
board.cards.item(id).update((card) => ({ ...card, x: 0.2 })); // writes only the fields that changed
board.cards.item(id).delete();
board.note.edit(0, 0, "Hello "); // index and count in UTF-16 code units, as text inputs count
board.network.setOnline(false); // airplane mode for this document, which simulators lack

const Card = ({ id }: { id: string }) => {
  // Re-renders for edits to this card only, from this phone or another.
  const card = useShared(board.cards.item(id));
  return card === undefined ? null : <Text>{card.label}</Text>;
};

const Status = () => {
  const network = useShared(board.network); // { id, port, linkCount, status: IDLE | SEARCHING | LINKED | OFFLINE }
  useSharedEffect(board.cards, ({ origin }) => {
    // Every edit to the map, LOCAL or REMOTE, without re-rendering: for a sound or a haptic.
  });
  return <Text>{network.status}</Text>;
};

// The note in a text input: what's typed goes out as it's typed, and what others type lands with the cursor kept.
<SharedTextInput
  text={board.note}
  multiline
  placeholder="A note you both write…"
/>;
```

Every handle is a `{ get, subscribe }` that `useSyncExternalStore` takes as it is, and also an `observe` that says what changed and where it came from: Reanimated's shared values and animated reactions, shared between phones rather than threads.

- **Texts** merge character by character. Two phones typing at the same place keep both words.
- **Maps** hold JSON entries by key. An object entry is a map of its own in Loro, so two phones changing different fields of one card at once both keep their change. Keys start with the phone's Loro peer id, so two phones never make the same one.
- **Schemas.** Every entry another phone wrote goes through the map's schema, zod's or any other [Standard Schema](https://standardschema.dev), and one that fails is left out, since an older or a broken app may have written it. The rest of the map still shows.
- **Saving.** Each phone saves its copy under the document's name, half a second after a change and on `leave`, in Application Support on iOS and in the app's files on Android. A file that doesn't parse is replaced by what the other phones have.
- **Before joining**, handles can be passed around and rendered, and nothing asks for the network. On iOS, the first `join` asks for the local network.

## How it works

- **Two replicas.** Each phone holds the document twice. The network's copy lives on two Tokio threads of the Rust peer's own, which merge other phones' edits into it and send from it, so networking and merging never run on the main thread or the JavaScript thread. The UI's copy changes only on the JavaScript thread, so the index a text input gives always matches the text it shows, however many remote edits are on their way.
- **Pulling.** A remote edit tells JavaScript only that something changed. JavaScript then pulls: the UI's copy imports what the network's has that it lacks, and comes back as JSON, each changed text as UTF-16 splices. `SharedTextInput` applies them to the text input and keeps the cursor by the character it was by. On iOS they land in place, as one edit the keyboard hears of as it does of its own: given a whole new text through NitroUI's `setText`, the keyboard would apply an autocorrection it had pending to the word being typed, writing letters nobody typed. On Android the text input is given the whole text, once the keyboard composes nothing.
- **Finding each other.** Each phone advertises its document through the system's own DNS-SD: Bonjour on iOS, network service discovery on Android, which speak the same protocol, so an iPhone and an Android phone find each other. The TXT record carries the document's name, the phone's iroh endpoint id and its addresses, so a phone that sees it needs no further lookup. The system's mDNS daemon does the multicast, so the app needs no multicast entitlement on iOS and no multicast lock on Android.
- **Linking.** iroh dials the addresses directly over QUIC, with its minimal preset: no relays, no address lookup and no port mapping, so nothing leaves the local network. QUIC's TLS 1.3 authenticates each end by its endpoint id, and the protocol name carries the document's name, so peers of different documents can't link even if one dials the other. Of two phones that see each other, the one with the smaller id dials, and the other dials after two seconds if it hasn't been dialed, so a link comes up once even if only one side saw the other.
- **Syncing.** A link carries one stream each way, of frames: a version vector, and the Loro updates the other side lacks. Every frame says what its sender has, so a link that drops and comes back picks up from where the documents are, not where the link was. The sender wakes on a change, sends everything missing since its last frame, and sleeps again, so a burst of edits goes out in as few frames as the link takes.
- **Going offline.** Links ping every second and die after five silent seconds, so a phone put into airplane mode shows as gone within seconds. Its edits keep landing in its own copy and go out in one frame when a link comes back. The demo's switch, and `setOnline(false)`, close the links at once instead.
- **Coming back.** A phone back from the background, or on another Wi-Fi, checks its sockets and addresses, advertises again, and starts browsing anew.

## On Android

The same Rust core, built as a static library for each ABI and linked into NitroUI's runtime, under the same TypeScript spec. Kotlin does what Swift does on iOS, and where Android works differently:

- **JNI.** A small C++ bridge passes strings as UTF-8 byte arrays both ways, since JNI's own string functions speak a modified UTF-8 that garbles emoji. Rust's threads attach to the JVM once, on their first event, and detach when they end.
- **iroh reads the network through Java.** On Android, iroh lists interfaces and DNS servers through the app's `Context`, so the first document hands Rust the JVM and the context once in the process's life.
- **Discovery** looks services up one at a time, as Android does, and a lookup that fails goes back in line after a second, unless discovery has lost the service meanwhile.
- **The lifecycle.** Coming back to the foreground is `ON_START` of the activity's lifecycle.

## Numbers

Release builds.

- **Size.** The Rust core built alone as a stripped shared library, which is roughly what an app gains: 4.3 MB on iOS arm64 (2.6 MB compressed) and 5.9 MB on Android arm64 (3.2 MB). The static libraries in the package are bigger, as the linker hasn't dropped what's unused yet.
- **Edit to the other phone**, as half a round trip of the demo's probes, each phone's JavaScript taking the edit in included: 1 ms median, 2 ms at the 95th percentile, between two simulators on one Mac. That's the code's share; the radio's is the rest. Between an iPhone 17 and a Galaxy A14 on home Wi-Fi, the Galaxy on 2.4 GHz with a weak signal: 19 to 24 ms median over three runs of 30, and 49 to 134 ms at the 95th percentile.
- **Offline to merged**, from coming back online with an edit made offline to seeing the other phone's echo of it: 8 to 22 ms between simulators, and 156 to 166 ms median between the phones, over three runs of five with the demo's offline switch. Airplane mode, which takes the Wi-Fi down too, is still to measure.

## The demo

- **The board.** **+** adds the next card in turn, fanned out from the last; drag one to move it, and it comes up on top. Both phones move it as it's dragged.
- **The note** is a `SharedTextInput`: type on both phones at once.
- **✈︎ Go offline** closes the links, as airplane mode would, for simulators and for trying merges without leaving the app.
- **⏱** times the network with the other phone: 30 round trips of a probe that the other phone marks as soon as it arrives, then five trips offline and back. The result shows under the status, in milliseconds, as median, 95th percentile and slowest.
- **Simulators** on one Mac find each other on loopback, since the Mac's firewall can drop LAN traffic to a simulator's app. An Android emulator has a network of its own, where those loopback addresses lead nowhere, so link it to a simulator by hand with `network.addRemote(id, "10.0.2.2:<port>")`, the simulator's id and port.
- Wi-Fi that keeps devices from seeing each other, as many office networks do, keeps the phones apart too. A phone's hotspot works, and needs no internet.

## What's here

| Path             |                                                                                                                                                                                               |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/`, `tests/` | The Rust crate: the peer and its iroh endpoint (`peer.rs`), links (`link.rs`, `wire.rs`), the UI's replica (`document.rs`) and the C functions (`abi.rs`), tested through those functions.    |
| `include/`       | The C header and module map that Swift imports as `LoroIrohCore`.                                                                                                                             |
| `package/`       | The Nitro module: its TypeScript (`src/`), the Swift (`ios/`) and the Kotlin and JNI (`android/`) that implement it, and `Package.swift`.                                                     |
| `example/`       | The demo app, with its iOS and Android projects, and the module's tests, which run inside it (`__tests__/`).                                                                                  |
| `scripts/`       | `build-ios.sh` builds the crate into `package/Frameworks/LoroIrohCore.xcframework`, `build-android.sh` into `package/android/libs`, and `third-party-notices.mjs` lists the crates they link. |

## Build and test

Rust from [rustup](https://rustup.rs), Node 24, pnpm 10, [Bun](https://bun.sh) 1.4 (NitroUI's CLI runs on it), and Xcode for iOS, or JDK 17 and the Android SDK with its NDK, as Android Studio installs them, for Android.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cargo test                     # the document and the networking, through the C functions
cargo clippy --all-targets -- -D warnings
scripts/build-ios.sh           # the xcframework the module links
pnpm install                   # also generates the module's bindings, with nitro-ui prepare
pnpm typecheck && pnpm lint && pnpm format:check
cd example
pnpm ios --device <UDID> --release   # builds the demo and opens it on that simulator
pnpm test --device <UDID>            # the module's tests, inside the demo on that simulator
pnpm device <team ID>                # a Release build on the iPhone connected by cable
```

And for Android:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
scripts/build-android.sh       # the static libraries the module links
cd example
pnpm android --device <serial> --release   # builds the demo and opens it on that phone or emulator
pnpm test:android --device <serial>        # the module's tests, inside the demo
```

The in-app tests link documents to each other through Bonjour, each test under a name of its own, so a demo open nearby doesn't get in the way. `cargo test --release -- --ignored --nocapture` times an edit across loopback. After changing Cargo.lock, `node scripts/third-party-notices.mjs` writes the package's notices again.

## License

MIT. Loro is MIT, iroh MIT or Apache-2.0, and NitroUI MIT. The prebuilt libraries link the crates in `package/THIRD-PARTY-NOTICES.md`.
