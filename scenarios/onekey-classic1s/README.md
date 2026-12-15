# OneKey Classic 1S scenarios

The OneKey Classic scenarios (`../onekey-classic/`, README there) on the
Classic 1S: the stock application 3.21.0 on the bootloader it carries,
driven on its four keys and, over USB, by wltemu's native Trezor host. The
1S keeps its wallet in its secure element, behind an encrypted session:
here that is `onekey.thd89`'s protocol-level stand-in for the SE's
application (docs/wallets/onekey.md, *Classic 1S: the SE protocol*), with
keys the emulator mints. A new mnemonic's entropy, the PIN check, the
BIP-39 seed, BIP-32 derivation and every signature come from that model;
each result is checked by the `btc` steps (outscript's BIP-39/32, script
verification and secp256k1; the model has its own BIP-39/32 on the same
purecrypto primitives).

| scenario | what it proves | independent check |
|---|---|---|
| `onboarding.wlt` | "Create New Wallet": the 12 words the device makes from the SE's random bytes, read off its phrase pages, its quiz answered, PIN 1234 (the mnemonic stored in the SE) | a valid BIP-39 mnemonic deriving the BIP-44 and BIP-84 addresses the device reports |
| `restore.wlt` | "Import Wallet": "abandon x11 about" typed on the 1S's letter wheel (`type-word.inc`), read back, PIN 1234; addresses shown and confirmed on the device | the vector's addresses and BIP-84 xpub |
| `passphrase.wlt` | passphrase protection enabled on the device; `TREZOR` from the host, confirmed on the device ("Confirm Passphrase"), the SE's seed computed with it | the passphrase seed's address |
| `sign-btc.wlt` | `SignTx`: output, amount, total and fee confirmed, then "Do you want to sign this Bitcoin transaction?"; the SE signs the input's digest | BIP-143/ECDSA verification against the spent output; outputs and fee |
| `sign-message.wlt` | `SignMessage`, confirmed on the device; signed by the SE | public-key recovery against the address |
| `pure.wlt` | the Classic 1S Pure (`onekey-classic1s-pure`): Device Info names the model "OneKey Classic 1S Pure" (3.11.0 on; earlier releases name it a 1S) | the firmware's own name for the board whose co-processor reports hardware version 984 |

What differs from the Classic's: the language list comes first ("English"
picked), "to continue" for "key to continue", "Enter your 12-words",
"displaying 12 words", "Enter **W**ord #N" on a letter wheel of eight places
(`type-word.inc`), "PIN is set" with no "!", "Passphrase encryption?",
"Confirm Passphrase", and a last "Do you want to sign this Bitcoin
transaction?" before signing. Shared parts: `recover-abandon.inc` (power-on
to a restored wallet and a USB session; `checkpoint restored`),
`type-word.inc`, `pin-1234.inc`, `setup-done.inc`.

On every published release, 3.7.1 to 3.21.0, both builds where two are
published (the Bitcoin-only `-btc-` and the full one): 80 of 80 pass on
the sixteen images that load, `--versions all --jobs 3`, 1042 s of wall
time, 2026-12-09. The older
releases' wording ("Use This Passphrase?", no full stops, "display 12
words", a message's "sign this Bitcoin transaction?" on 3.7.1 and 3.9.0)
is taken where it shows. On rsemu 0.0.30 (2026-12-10): 100 of 100 on
twenty images, 2125 s: 3.14.0, whose bare file is one byte short, and
3.10.0-3.10.2, published only so, load from their assets with the SE app
appended, which the listing offers in their place (docs/wallets/onekey.md,
*Classic 1S: the SE protocol*). On rsemu 0.0.33 (2026-12-13), with the
25 MHz crystal as the MCU's `hse-hz` parameter: 100 of 100 again. On the rsemu 0.2
crates (2026-12-13): 100 of 100.

```sh
wltemu matrix --model onekey-classic1s --versions all --jobs 3 \
  --scenario onboarding.wlt,restore.wlt,passphrase.wlt,sign-btc.wlt,sign-message.wlt
```

**The Classic 1S Pure** runs the same five on the same releases: it is the
1S's board with its BLE co-processor reporting hardware version 984, which
is how the firmware knows it is a Pure (docs/wallets/onekey.md, *Classic 1S
Pure*). On every release (2026-12-16, `--versions all --jobs 2`): the
five pass 100 of 100 on the twenty images, and `pure.wlt` passes on the
fifteen from 3.11.0 on; 3.7.1-3.10.2 name a Pure "OneKey Classic 1S", so
it fails there by design:

```sh
wltemu matrix --model onekey-classic1s-pure --versions all --jobs 2 \
  --scenario onboarding.wlt,restore.wlt,passphrase.wlt,sign-btc.wlt,sign-message.wlt,pure.wlt
```

The 1S's co-processor model reports a full battery (`ble-battery`,
machines/onekey-classic1s.board), drawn in the status bar and carried in
`Features`; the Pure's reports none. With it the 1S's five passed 100 of
100 again on the same day (`--jobs 2`, 2214 s).

## Prerequisites

1. A release build: `cargo build --release`.
2. The firmware: `image fw:3.21.0` (the Bitcoin-only build, listed first),
   fetched from OneKey's GitHub releases and checked against the release's
   digest (3.7.1, 3.9.0 and 3.11.0 have none: unverified, their SHA-256
   pinned at first download). It carries its bootloader. The
   SE's own application (`thd89_app_*.enc`) is not used: it cannot run.
   Never commit images.
3. The glyph font `onekey-classic1s.glyphs`: the Classic's
   (`onekey-classic.glyphs`, learned from emulator renders of the vendor's
   font, so not in the repository) serves the five as it is, on every
   release; copy it under that name beside the scenarios or in
   `~/.local/share/wltemu/glyphs/`. `pure.wlt` also needs four glyphs of
   3.21.0's Device Info (the small capitals' `H` and `V`, its brackets),
   learned into that local font with `wltemu glyphs learn` (2026-12-16).
