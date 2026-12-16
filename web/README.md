# wltemu web UI

A Vue 3 + Vite app that drives wltemu through one of two backends
(`src/backend.js`):

- **wasm** — wltemu compiled to `wasm32-unknown-unknown`, running in the tab.
  This is what <https://rsemu.github.io/wltemu/> serves.
- **server** — a native `wltemu serve` on your machine, over a WebSocket: the
  same page, the emulator at native speed, and no CORS limits on firmware
  downloads. Selected when the server injects `window.WLTEMU_SERVER`, or by
  `?server=ws://host:port/ws`.

Both backends answer the same calls, which mirror `src/wasm.rs`. The run loop
differs: with wasm the page drives the emulator from `requestAnimationFrame`;
with the server, the server runs it natively and pushes screen updates (dirty
rectangles), speed and entropy counters, and the page only renders them
(`App.vue`'s `start()`, `src/serve/session.rs` for the wire format).

| Path | |
|---|---|
| `src/backend.js` | the two transports; the whole JS side of the wasm ABI |
| `src/firmware/` | version listings and downloads per firmware source (docs/firmware.md), downloads kept in Cache Storage |
| `src/App.vue` | layout, the event console |
| `src/bitbox.js` | the BitBox02 host session over either backend (`BitboxHost`), and the one-line summary of its results |
| `src/scenarios.js` | scenario runs behind a transport (`ServerScenarios` over `wltemu serve`, `WasmScenarios` in the tab), and the fold of their events into what the panel shows |
| `src/scenario-worker.js` | the Web Worker an in-tab scenario run happens in (its own instance of the module) |
| `src/fonts.js` | glyph fonts the user picked for in-tab runs, kept in local storage |
| `virtual:wltemu-scenarios` | the repository's `scenarios/` texts (`.wlt`, `.inc`, `.psbt`, `.txt`), bundled at build time (`vite.config.js`) |
| `src/components/` | `ModelList`, `DeviceFace`, `FirmwarePanel`, `StatePanel` (save states, storage), `CameraPanel` (camera / QR scanner), `BoardPanel` (replug, USB power, NFC, the smartcard, the model's notes), `TrezorPanel`, `BitboxPanel` (the BitBox02 host), `KeepKeyPanel` (the KeepKey host), `JadePanel`, `LnbitsPanel`, `ColdcardPanel`, `CardPanel` (the host panels, below), `HardwareSheet`, `ScenarioPanel` (the scenarios tab) |
| `src/capabilities.js` | what the page offers a model, from the catalog: its host panel, lens, microSD slot, NFC, battery, smartcard, and the notes on what cannot be done (the table below) |
| `src/hosts.js` | what the Jade, LNbits and Coldcard panels share: the session on the running wallet, its history pushed (server) or polled (tab) |
| `src/states.js` | save states and the images they need, the prefix states of in-tab scenario runs, and the files chosen for them (images, resource packages, includes, the files steps read), in IndexedDB |
| `e2e/` | the browser tests (below) |
| `public/wltemu.wasm` | *not committed*: copy the cargo build product in |

## Build

```sh
# from the repository root: the browser cdylib
cargo rustc --crate-type cdylib --target wasm32-unknown-unknown \
    --no-default-features --features web --release
cp "$(cargo metadata --format-version 1 --no-deps | jq -r .target_directory)"/wasm32-unknown-unknown/release/wltemu.wasm web/public/

cd web
npm ci
npm run dev      # http://localhost:8080
npm run build    # dist/, what Pages publishes
```

## Local server

```sh
cd web && npm ci && npm run build && cd ..   # web/dist; no wltemu.wasm needed
cargo run --release -- serve                 # http://127.0.0.1:8080/
```

`--listen ADDR` (default `127.0.0.1:8080`; keep it on loopback), `--web-dir DIR`
(default `web/dist`, looked up in the current directory, then the source tree
the binary was built from). The server serves `dist/` from disk and adds
`window.WLTEMU_SERVER` to `index.html`. It accepts `Host: localhost` or an IP
literal only, and a WebSocket only from the origin it served the page from.

**Engine.** Over a server, the device view's header has an engine choice,
*interpreter* or *JIT* (rsemu's translated engine; docs/automation.md,
"Engines"), starting on the server's own (`wltemu --engine jit serve`). It
applies to each wallet booted from then on; changed while one runs, the
wallet goes on from where it is on the other engine (the page saves its
state and the server loads it back on a re-opened wallet: the run is the
same on both). Beside it, *on JIT* / *on interpreter* is the engine the open
wallet actually runs on; when the server could not use the JIT (a board with
no ARMv7-M core, a host rsemu has no code generator for) it says so in the
log and the tooltip. *JIT* is disabled when the server was built without
the `jit` feature (`cargo build --release --features jit`). The tab has no
choice: the browser build runs the interpreter, and its header says so.

The scenarios tab has the same choice among a run's options (one choice:
changing it there changes the device view's too), and a server run goes on
it (`runScenario`'s `engine`, which wins over a scenario's `engine` header).
Beside the run's progress, *on JIT* / *on interpreter* is the engine its
cores actually ran on, amber with the reason in the tooltip when the JIT was
asked for and could not run; the run's log opens with the same. In-tab runs
show *on interpreter*.

The **scenarios** tab (`?view=scenarios`) runs the end-to-end scenarios
under `--scenarios DIR` (default `scenarios/`) on the server and shows them
live: the screen, the steps, host output, captured variables, screenshots and
the report (docs/automation.md, "Scenarios from the web UI"). Runs keep and
resume prefix states (`checkpoint`) in the server's cache (`--prefix-state
DIR`, default `~/.cache/wltemu/fw/prefix-states`); a resumed run shows
*resumed from checkpoint NAME*.

The browser-only build runs the same tab without a server: the repository's
scenarios are bundled into the page, and the same runner runs them in a Web
Worker (docs/automation.md, *In the browser*). Firmware comes from the
published sources (`fw:<version>`, and `bootloader auto` for the Model T,
KeepKey and OneKey) or an upload. Scenarios that read the screen need their glyph font, which is
learned from vendor renders and so not shipped: the panel asks for the file
once and keeps it in the browser; a scenario with a `state` header asks for
its `.wltstate` the same way (a file, or a state this browser keeps).
The files a run reads are listed by the library, as the CLI resolves them
beside the scenario or from its firmware cache (the `needs` call,
src/wasm/scenarios.rs): an `include` the bundle lacks, an `image`,
`bootloader` or `resources` header's file (a path, the OneKey Touch's
`resources auto` package, a OneKey's `bootloader auto`), and what the
steps read (`trezor upload`, `card insert`/`card put`, `camera`, `ckcc`,
`btc multisig-address`), their `$` variables expanded as the run will
where a constant `env` sets them. The panel shows a box per file, fetched
from the published source when the run starts or chosen once and kept in
IndexedDB (checked against its pinned SHA-256 where it has one; the
resource package's host allows no other origin, so it is chosen). Text
files beside the scenarios (`.psbt`, `.txt`) are bundled and need no box.
An include, image, bootloader or package the page cannot get fails the
run before it boots; a step's file fails that step, saying why.
Prefix states (`checkpoint`) are kept in IndexedDB, under the names the CLI
uses salted with this `wltemu.wasm`'s hash; the *Save state* panel's
*storage* view shows them and clears them. `host`/`bridge` steps need the
server.
To try it locally:

```sh
# after the Build steps above (wltemu.wasm in public/, npm run build)
cd dist && python3 -m http.server 8000
# http://127.0.0.1:8000/?view=scenarios&scenario=trezor-t1b1/onboarding.wlt
# choose ~/.local/share/wltemu/glyphs/trezor-t1b1.glyphs in the font box, run
```

To work on the UI with Vite's dev server against a native emulator:

```sh
cargo run --release -- serve --allow-origin http://localhost:5173
npm run dev -- --port 5173   # open http://localhost:5173/?server=ws://127.0.0.1:8080/ws
```

## Host panels

Under a running wallet's screen, the page is the host software, over the
wallet's USB (or serial) link, as the vendor's desktop tool would be. Each
panel is one library call per action (`src/drive/panel.rs`), answered by
the module's `wltemu_*` export in the tab and by `wltemu serve`'s calls of
the same names, so both backends do the same thing; a session's history
(both directions, every message's fields) shows as the Trezor panel's.
The device keeps running meanwhile: whatever it asks a person to confirm is
confirmed on the device face. One host session at a time.

| panel | wallets | what it does |
|---|---|---|
| Trezor host (`TrezorPanel`), BitBox02 host (`BitboxPanel`), KeepKey host (`KeepKeyPanel`) | Trezor, OneKey; BitBox02; KeepKey | docs/automation.md, their sections |
| Jade host (`JadePanel`) | Jade v1.0, v1.1, Plus, Core | `get_version_info`, `auth_user`; a mnemonic restored as a temporary wallet (`debug_set_mnemonic`, development builds); `get_xpub`, `get_receive_address` (the variant from the path), `sign_message`, `sign_psbt` (pasted or a file; the signed PSBT downloaded or reused); any method with JSON params. **PIN setup is not modelled**: it needs Blockstream's PIN server, so a wallet saved under a PIN cannot `auth_user`; the panel says so |
| LNbits host (`LnbitsPanel`) | Bowser on the T-Display | pairing (the code the device shows, beside the host's), then every command sealed: `/restore`, `/wipe` (a new wallet), `/password`, `/seed`, `/xpub`, `/address`; a PSBT sent in chunks, each acknowledgement awaited, reviewed on the device, `/sign`, the signed PSBT downloaded; any command line |
| Coldcard host (`ColdcardPanel`) | Coldcard Mk3, Mk4, Mk5, Q (stock firmware, and CatCard in its ckcc USB mode) | the ckcc protocol: the encrypted link (v1, v2, v3), version, chain, `mitm` check, account xpub, an address shown, a message signed, a PSBT signed (or finalized), a backup downloaded, a passphrase, any request |
| microSD card (`CardPanel`) | Coldcard (the Q's two slots), BitBox02, Passport, Specter DIY and Shields | the card in the slot: a file put on (a blank card made if the slot is empty), the files listed, downloaded, removed; a blank card, an image inserted, ejected, downloaded. The FAT work is `src/fatlite.rs`, in the tab and on the server alike |

Open points: Jade's published builds (the development channel included)
take no mnemonic over the RPC, so a Jade wallet is set up on the device
first (Options -> Temporary Signer); and a save state of a Jade does not
load (`snapshot error: a DMA descriptor walk 2560 bytes into a 0-byte
buffer`, rsemu-dev-esp32 0.2.3's DMA walker refusing a finished walk's byte
count), so a restored Jade cannot be saved and resumed in the page yet.

## Web UI: what each wallet needs and where it is

Every model that runs, from a blank device to set up and signing: the
controls on its face (`DeviceFace`: buttons and keys by label, a joystick
drawn as one, *both* for a two-button chord; on a touch panel a click is a
tap, a held click a hold, a drag a swipe), the panels under it, and what
cannot be done in the page. *Board* is the board panel (*replug* everywhere
it is modelled; its note says the rest); *card* the microSD card panel;
*camera* / *scanner* the lens row. The notes are `src/capabilities.js`'s,
shown in the board panel; each comes from the wallet's
`docs/wallets/*.md`. `e2e/wallets.mjs` checks every row's controls and
panels (below).

| model | face | panels | to set up and sign | limits |
|---|---|---|---|---|
| Coldcard Mk3 (`coldcard-mk3`) | keypad 0-9 ✕ ✓ | Coldcard host, card, board | the factory self-test (the card out and in, every key, *Ship W/O Bag*), then on the device; PSBTs by card or ckcc | — |
| Coldcard Mk2 (`coldcard-mk2`) | keypad | Coldcard host, card, board | — | **needs a Mk2 bootloader**, which nobody publishes: every release carries the Mk3's, which stops on the ATECC508A |
| Coldcard Mk4, Mk5 (`coldcard-mk4`, `-mk5`) | keypad | Coldcard host, card, board (*nfc tap*) | as the Mk3, plus an NFC tap in the self-test; a `-factory` image | 5.3.0–5.4.3 fail their own self-test's card step |
| Coldcard Q (`coldcard-q1`) | QWERTY keyboard | QR scanner, Coldcard host, card (slots A and B), board (*pull usb power*, *nfc tap*) | the self-test: USB power pulled and plugged, NFC, both slots, the bag's barcode scanned (any digits), *replug* | about 5× slower than the device |
| Trezor Model One (`trezor-t1b1`) | left, right, *both* | Trezor host, board | Trezor panel: *Initialize*, *new wallet* (or recovery by the form); confirm with the buttons | *replug* not modelled |
| Trezor Model T (`trezor-t2t1`) | touch | Trezor host, card (a note), board | a listed version (on the bootloader its manifest names), then as the Model One; swipe by dragging, hold to confirm | **SD protect**: the microSD socket is not modelled |
| Trezor Safe 3 (`trezor-t2b1`, `-t3b1`) | left, right, *both* | Trezor host, board | as the Model One; *both* picks the middle choice, right held confirms | 2.9.0 needs a *replug* after its first boot |
| Trezor Safe 5 (`trezor-t3t1`) | touch | Trezor host, card (a note), board | as the Model One; hold about 3 s to confirm | the microSD socket (unconfirmed) is not modelled |
| Trezor Safe 7 (`trezor-t3w1`) | touch, power | Trezor host (THP on), board | a listed version (it boots on the bootloader it carries, made in the page or by the server); THP: *pair*, *code entry*, the six digits off the screen, *end pairing*, *new session* | no Bluetooth host; the TROPIC01 update is not modelled |
| OneKey Classic, Classic 1S, 1S Pure (`onekey-classic`, `-classic1s`, `-classic1s-pure`) | up, down, back, ok | Trezor host, board | on the device (new wallet, the quiz, the PIN); addresses and signing from the Trezor panel | Classic 2.x stops at "Unknown bootloader"; the 1S's SE is a protocol-level stand-in |
| OneKey Touch (`onekey-touch`) | touch | Trezor host (*onekey factory*), board | the factory tests on the screen, then *onekey factory* (serial, certificate, reboot), then on the device | needs its resource package |
| OneKey Pro (`onekey-pro`) | touch | Trezor host (*onekey factory*), camera (a note), board | as the Touch | **the camera**, fingerprint sensor and NFC are not modelled |
| Passport Founder's Edition, Batch 2 (`passport-founders`, `-batch2`) | keypad: digits, arrows, select, back, fn, power | camera, card, board | Manual Setup on the device; the backup to a card; PSBTs by camera (QR, *close* for a dense one) or card | **2.0–2.3: Foundation's online Security Check cannot be passed** (2.4.0 on); Batch 2 2.0.1–2.0.3 draw nothing (rsemu#294) |
| Krux on the M5StickV, Amigo, Dock, Cube, Yahboom, WonderMV, WonderK PRO, TZT, Embed Fire (`krux-*`) | the board's buttons (a, b, c, x, power; the Dock's encoder as cw / ccw), touch where it has one | camera, board | on the device; mnemonic and PSBTs by camera | no microSD (the TF slot is not modelled); WonderK PRO: taps after the first read as swipes (rsemu#304); Embed Fire's OV2640 variant (rsemu#306); about 0.04× real time |
| SeedSigner (`seedsigner`) | joystick (up, down, left, right, press), key1-3 | camera, card (a note), board | on the device; SeedQR and PSBTs by camera | minutes to Home in the tab (rsemu#285): the local server is the practical way; its microSD is the OS image the firmware panel loads |
| BitBox02, BitBox02 (Optiga) (`bitbox02`, `-optiga`) | touch: the upper and lower halves are the two sliders | BitBox02 host, card, board | BitBox02 panel: pair (code confirmed on the device), *create wallet* (password typed and held with *hold both*), backup to the card or as words; restore from words or a card (a card image goes in through the card panel) | attestation and a host-entered passphrase not modelled |
| BitBox02 Nova (`bitbox02-nova`) | touch | BitBox02 host, card (a note), board | as the BitBox02, backups as words | the microSD socket and the Bluetooth host are not modelled |
| Specter DIY (`specter-diy`) | touch | QR scanner, card, board | *replug* after the first boot's read protection; on the device; PSBTs by the scanner (or the card) | USB host commands need USB switched on on the device; no host panel (the text protocol is the scenarios' `usb line`) |
| Specter Shield, Shield Lite (`specter-shield`, `-lite`) | touch | QR scanner, card, board (*insert / pull smartcard*) | as the DIY; the PIN and key on the smartcard | the card is an APDU-level stand-in; no battery gauge |
| KeepKey (`keepkey-k1-14`) | confirm | KeepKey host, KeepKey messages, board | KeepKey panel: *Initialize*, new wallet or recovery, each page held (*hold button*); open a listed version (its boot code is fetched) | an uploaded release needs its boot code; 5.1.0–5.4.1 have none that runs them |
| Jade v1.0, v1.1, Plus, Core (`jade-*`) | v1.0: wheel-left, wheel-right, wheel, front; v1.1: left, right, wheel, front; Plus, Core: left, right, front | Jade host, camera (not the Core), board | **on the device via Options → Temporary Signer**; signing from the Jade panel | **a PIN needs Blockstream's PIN server**, not modelled; the v1 camera sees black (rsemu#290); the Plus's and Core's USB on 1.0.32, 1.0.33, 1.0.42 (rsemu#321); minutes to boot in the tab |
| LNbits Bowser on the T-Display (`lnbits-tdisplay`) | accept, cancel | LNbits host, board | accept the hash, *pair* within 10 s, then new wallet or restore and sign from the LNbits panel | 0.8.0 cannot sign (no chunked PSBT); its microSD and keyboard modules are not modelled |
| Cardware (`cardware`) | back, ok, up, down | camera, board | restore on the device, *replug* when it asks | **signing**: no camera frame reaches the firmware whole yet (rsemu#313, rsemu#314); no image is published (`tools/cardware/build.sh`) |

## Browser tests

`e2e/run.mjs` drives the page in a headless Chrome over the DevTools
protocol, as a person would, against both backends: the Pages build served
as static files (wasm), and the same build behind `wltemu serve`. It needs
no npm package beyond the build's (Node >= 22 has the WebSocket the protocol
runs over), a Chrome or Chromium already installed (`$CHROME`, else the
usual paths), and the two Rust build products:

```sh
# from the repository root
cargo rustc --crate-type cdylib --target wasm32-unknown-unknown \
    --no-default-features --features web --release
cp target/wasm32-unknown-unknown/release/wltemu.wasm web/public/
cargo build --release                      # target/release/wltemu, or set $WLTEMU_BIN

cd web && npm ci
npm run test:browser                       # both backends: under a minute without a firmware cache
npm run test:browser -- --mode wasm        # one of them (wasm | server)
npm run test:browser -- --only "save"      # tests whose name contains it
npm run test:browser -- --headed --keep    # watch; leave the browser open on a failure
npm run test:browser -- --slow             # also a real scenario run (minutes)
```

It builds the page into a temporary directory with the scenarios of
`e2e/scenarios/` added under `e2e/` (`WLTEMU_EXTRA_SCENARIOS`, read by
`vite.config.js`; a normal build has none), starts a static server and
`wltemu serve --listen 127.0.0.1:0` on it, and runs every test in a fresh tab
of a throwaway profile per backend. The images are synthetic
(`e2e/fixtures.mjs`: the same few-instruction images the Rust tests build).
Coinkite's list is synthetic too: the test build pins a fresh RSA key in
place of Coinkite's release key (`WLTEMU_E2E_COINKITE_KEY`, a module read by
`vite.config.js` in place of `src/firmware/coinkite-key.ts`; a normal build
never sets it), the tests clearsign a `signatures.txt` with it
(`fixtures.mjs` `pgpKey`), and the tab's requests to the archive are answered
over the DevTools protocol (`Page.route` in `cdp.mjs`), so the page's whole
path runs, signature check included. With `--no-build` that test skips.
Tests that want a published image (the Trezor host talking to a Model One,
a listed version fetched by the server, `--slow`'s scenario) take it from
the firmware cache (`~/.cache/wltemu/fw`, or `$WLTEMU_FW_CACHE`) and skip
without it. A failure prints the page's console and log and keeps a
screenshot.

| test | what it checks |
|---|---|
| firmware upload, stop, resume, restart | an upload boots; *stop* halts it (the console shows where); *run* runs on; *restart* boots the same image again; the same file chosen twice boots twice |
| save state | save (named, listed, downloaded as `.wltstate`); load onto another image (the one it was taken on is re-opened); a file that is not a state and a state of another model are refused |
| engine | over the server: a wallet booted on the JIT shows *on JIT*; switched to the interpreter while it runs and back, it goes on, and halts where the image spins (skipped when the server lacks the `jit` feature). In the tab: no choice, *interpreter* |
| storage | the storage view lists states and images with sizes; deleting the states drops the image they needed |
| bootloader in flash | a release brings its bootloader; an application alone then runs on it; *boot directly* runs it without |
| trezor host: generic form | `GetAddress` with a multisig of two pubkeys (nested messages, paths, hex bytes) and two signatures (repeated bytes): what was sent, field by field; *edit & resend* refills the form and the changed message goes out |
| bitbox host: the panel's calls | (synthetic image) on a BitBox02: the session starts, `info` goes out, a blank card goes in and out, a password typed queues taps that *drop queued taps* clears, a character the keyboard lacks is refused, the session ends |
| bitbox host: pair and create a wallet | (cached BitBox02 9.29.0, bitcoin-only) the orientation tapped, `info`, `reset`, `pair` with the code shown and confirmed on the device, a blank card in, *create wallet* with the password typed twice and held, the backup to the card ("Is today?", held), `device_info` initialized, the account zpub |
| keepkey host: set up and get an address | (cached KeepKey 7.14.2 and its boot code; in the tab the page's own fetches answered from the cache) `Initialize`, *new wallet* with the session answering `EntropyRequest`, each backup page confirmed with *hold button* until `Success`, then a BIP-84 address |
| firmware panel over the server (offline) | a `wltemu serve` of its own on a cache holding a CatCard list and image, the network a dead proxy: Coinkite's list fails in its place, 9.9.9 is listed, fetched by the server (verified) and boots; *restart* has the server fetch it again; a state saved on it, loaded after another image ran, re-opens it through the server; the storage view lists it as the server's |
| firmware list steers to the factory image | a synthetic Coinkite list of a Mk4 release (plain build listed first) and an older plain build: the list puts *9.9.9 (factory)* first and marks the plain builds *needs factory image first*; `?version=9.9.9` opens the factory build (in the tab: verified, boots, and the plain build then boots on the bootloader it left; `?version=9.9.8`, with no factory build, opens as asked with a warning). Over the server, whose Coinkite list is checked against Coinkite's own key, the server's `firmwareList` answer is replaced by the same release in its shape (its order and `needsFactory` are tests/serve.rs's) and the test checks that the page asks the server for the factory file |
| jade host (synthetic) | on a Jade v1.1 image that spins: the PIN note; `get_version_info` and `debug_set_mnemonic` go out (the words and `temporary_wallet` in its fields); a params box that is not JSON is refused; the session ends |
| lnbits host (synthetic) | on a Bowser release that spins: *pair* sends `/pair` and waits for the device's key (no PSBT meanwhile); a command line goes out; in a new session a PSBT's `/psbt-begin` goes out and its acknowledgement is awaited |
| coldcard host and microSD card (synthetic Mk3) | the Mk3 starts on link v1; a session and an xpub request queued; a file put on an empty slot (a blank card made), listed, downloaded byte for byte, removed; eject; a blank card |
| jade host on a development Jade v1.1 1.0.42 | (cached image; the tab with `--slow`) the version info (board, `UNINIT`), asked again until the serial link is up; `debug_set_mnemonic` and `get_xpub` refused (-32002) and shown as failures. A restored wallet's signing is the scenarios' (`scenarios/jade-v1-1/`): published builds take no mnemonic over the RPC, and a Jade save state does not load yet (below) |
| lnbits host on Bowser 0.8.3 | (cached release; the tab with `--slow`) the image hash accepted on the device face, paired (the code the device logs), *abandon x11 about* restored, the BIP-84 account key (a zpub) and fingerprint are the mnemonic's, the code the device showed is the host's |
| image reports | the panel's report of a Trezor, Passport, Specter DIY and BitBox02 image (no page error on any) |
| firmware from the server's cache | (cached images) a listed Model One 1.12.1 fetched by the server boots and restarts; a OneKey Classic 3.12.0 boots on its pinned stock bootloader 2.0.0 and draws |
| camera | on a Passport: a QR code of text, a PNG, nothing |
| camera: QR distance | on a Passport: the distance choice offers *normal* and *close*; a dense UR shown *close* is logged *held close* and shown as *QR (close)*, then at *normal*; a text too long for any code is refused by the emulator |
| scenarios tab | a scenario on an uploaded image runs to *passed* |
| scenarios tab: resumed | a scenario with a `checkpoint` run twice: the second resumes there (*resumed from checkpoint*, the kept steps marked) and ends on the same screen; in the tab, the storage view lists the prefix state and *clear* makes the next run start over (`wltemu serve` keeps its states in the test's work directory) |
| scenarios tab: engine | over the server: a scenario with a `checkpoint` run on the JIT shows *on JIT*, then on the interpreter *on interpreter*, resumes from the prefix state and ends on the same screen; the device view's choice follows (skipped when the server lacks the `jit` feature). In the tab: no choice, *on interpreter* |
| scenarios tab: `state` header | (tab only) a scenario's `state save` file, kept in the browser, chosen for another scenario's `state` header, which runs from it |
| scenarios tab: `trezor upload fw:VERSION` | in the tab: the file box lists the image; with none kept and no such version published the step fails saying why; a file chosen is kept (still there on a fresh page, forgotten with its ✕) and the step reads it. Over the server: the step fails saying the cache has no such version |
| scenarios tab: `resources` | a OneKey Touch stand-in with a tiny synthetic ZIP as its package: in the tab the run first fails asking for it, then runs with the file chosen; the server reads it beside the scenario |
| scenarios tab: files beside the scenario | an include the bundle lacks, an `image` named by a path and a `btc multisig-address` file named by a variable the include sets: in the tab the page asks for each (the name shown as unknown until the include is kept, then expanded), the run fails before booting without the include, the step fails without its file, and with all three kept it passes; the server reads them beside the scenario |
| scenarios tab: `resources auto` | (tab only) `onekey-touch/first-screen.wlt` names 4.12.0's package and the pinned bootloader; a chosen file that is not the package is refused (SHA-256); another version names its own; an upload has no version to name one by |
| wallets: *family*: the right panels and controls | one per family (Coldcard, Trezor, OneKey, Passport, Krux, SeedSigner, BitBox02, Specter, KeepKey, Jade, LNbits, Cardware), every model of it opened (a synthetic image where `fixtures.mjs` has one, else a cached release, else that model is skipped): every key of its face by label (the joystick, the keyboard, *both*, the touch hint), its lens (camera, scanner, or the note of one not modelled), its card panel (or its note; the Q's two slots), exactly its host panels (THP on for the Safe 7, *onekey factory* on the Touch and Pro), the board panel's controls (*nfc tap*, *usb power*, *smartcard* where they belong) and its note; *replug* done, or refused and greyed out; the Shields' smartcard pulled and pushed back |
| smoke: *a published image* | (cached images) open it, wait for its first screen to settle (a still screen, or an animation's cycle; waits and holds in the device's time, from the page's ×speed), use one control, and see the screen settle on another: Coldcard Mk3 (ok), Passport (select), BitBox02 (a tap on the lower slider) on both backends; Safe 7 (a listed 2.13.1 on the bootloader it carries; a touch on the menu), OneKey Classic 1S (ok), Specter DIY (*replug* from the board panel), Jade v1.1 (right), Bowser (accept), Cardware (an image built by `tools/cardware/build.sh`, named by `$WLTEMU_CARDWARE_BIN`; down) over the server, in the tab with `--slow`; Krux (StickV) and SeedSigner with `--slow` |
| `--slow`: a firmware update | `trezor-t1b1/bootloader-update.wlt` on cached 1.14.2 and 1.14.3 (in the tab, 1.14.3 chosen in the file box) |
| `--slow`: `resources auto` | `onekey-touch/first-screen.wlt` with the cached `touch-res-4.12.0.zip` (chosen in the tab) and the learned font; the image and bootloader are fetched (network) |

CI runs them on both backends (`.github/workflows/ci.yml`): the wasm job
after the page build, the test job against the debug `wltemu` that
`cargo test` built. Only the synthetic tests run there (no firmware cache).
That debug binary is fast enough because debug builds optimise the
dependencies, where all the emulation is (Cargo.toml, `profile.dev.package."*"`
at opt-level 1). Measured on two cores (`taskset -c 2,3`), the
checkpoint scenario (750 ms of virtual time): 5.7 s with the dependencies at
opt-level 0, 0.87 s at 1, 0.79 s at 2, 0.66 s for the release binary; rsemu
alone at 1 gives 2.8 s (the crates it calls matter too). The server path
adds nothing measurable on top of the emulation: `wltemu script` and a
server-mode run of the same scenario take the same time. The browser tests'
scenario runs, server mode, two cores: 2.6 s and 11.6 s before, 0.8 s and
2.3 s after.

Firmware images are fetched by the browser straight from their publishers
(Coldcard archive, data.trezor.io) or dropped in by the user; nothing is
uploaded anywhere. Over `wltemu serve` the server lists and fetches them
instead, into its firmware cache with `wltemu fw`'s checks, and the bytes
stay there: the page keeps only where an image came from, and a restart or
a save state's re-open has the server fetch it again from its cache. A
release that needs its stock boot code (Model T and the Safes, OneKey
Classic, Touch and Pro, KeepKey) boots on what `bootloader auto` names for
it, on either backend.
