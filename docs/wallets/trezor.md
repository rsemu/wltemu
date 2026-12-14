# Trezor

**Provenance:** the Trezor firmware, its bootloaders and the documentation in
its repository are GPL-3.0. Never read them (CLAUDE.md). Sources here are
datasheets of the parts, public teardowns and FCC filings, and black-box
observation of the published images and of the host software.

## Boards

Every hardware fact below is `[?]` until a source is cited here.

| internal | model | MCU | SE | display | input |
|---|---|---|---|---|---|
| T1B1 | Model One | STM32F205 (RET6, later RGT6 [?]), 1 MiB of flash in use, 120 MHz | — | 128×64 OLED, SSD1306 command set, 4-wire SPI | 2 buttons |
| T2T1 | Model T | STM32F427VI (Cortex-M4F) | — | 240×240 TFT (ST7789V-class, 8080 via FMC) | capacitive touch (FT6206-class), microSD |
| T2B1 | Safe 3 rev. A | STM32F42x/F43x-class (F427 [?]), the Model T's layout | OPTIGA Trust M [?] (0x30 on I2C2) | 128×64 OLED on SPI4, SSD1306-class [?] | 2 buttons |
| T3B1 | Safe 3 rev. B | STM32U5 with the crypto blocks (U585 [?]), TrustZone on | OPTIGA Trust M [?] (0x30 on I2C1) | 128×64 OLED on SPI1, SSD1306-class [?] | 2 buttons |
| T3T1 | Safe 5 | as the T3B1 | OPTIGA Trust M [?] (0x30 on I2C3) | 240×240 TFT, ST7789V-class [?], 8080 via FSMC | touch (FT6x06-class [?], 0x38 on I2C1), haptic |
| T3W1 | Safe 7 | STM32U5-class | OPTIGA Trust M + TROPIC01 | colour, touch | touch, BLE, battery, wireless charging |

The internal names and firmware slugs are confirmed (`data.trezor.io`).

## Image format

`src/firmware/trezor.rs`: `TRZR` (Model One ≤ 1.7.x, 256-byte header),
`TRZF` (Model One ≥ 1.8, 1024 bytes), `TRZV` vendor header + `TRZF` (Model T
and later). Learned from the images; every field relied on is cross-checked
against the file length, the manifest version and the URL's slug. Model One
1.8.0 to 1.11.2 are a `TRZR` header whose code is a whole `TRZF` image (for
older bootloaders to install).

## Model One (T1B1)

`machines/trezor-t1b1.board`, `src/wallet/trezor/t1.rs` (shared helpers in
`src/wallet/trezor/boot.rs`), `tests/trezor_t1b1.rs`. Status in the catalog:
**Runs**.

### Board facts and how each was established

Everything was learned by running published bootloaders and firmware on
rsemu's `stm32f205` and reading what they programmed (GPIO `MODER`/`PUPDR`/
`AFR`, `SPI1_CR1`, RCC), plus the datasheets.

| fact | source | confidence |
|---|---|---|
| MCU is an STM32F205, Cortex-M3 | the images run on the F205 model; the clock tree they program is RM0033's | high |
| 1 MiB of flash | firmware 1.12.1 is 763,676 bytes and is placed at `0x0801_0000`, past a 512 KiB array, and boots | high (observed) |
| Marking STM32F205RET6, later RGT6 | third-party dev-kit page ([mcudev](https://mcudev.github.io/trezor-dev-kit)) | low `[?]`: no board photo checked |
| 120 MHz from an 8 MHz HSE (PLL M=8 N=240 P=2 Q=5), APB1 /4, APB2 /2 | `RCC_PLLCFGR = 0x0540_3C08`, `RCC_CFGR = 0x940A` at the bootloader's hand-off | high for the setup; the 8 MHz crystal is inferred from the arithmetic (48 MHz for USB) |
| OLED on SPI1: SCK PA5, MOSI PA7 (AF5), master mode 0, PCLK/8 | `GPIOA_AFRL = 0x5050_0000`, `SPI1_CR1 = 0x54` | high |
| OLED CS = PA4, D/C = PB0, RESET = PB1 | outputs configured; with this wiring every bootloader and firmware draws correctly on the SSD1306 model, any other swap does not | high |
| OLED speaks the SSD1306 command set, 128×64 | correct pictures from all 38 releases | high (the controller's part number is not confirmed) |
| Buttons: switches to ground on PC5 (left) and PC2 (right), MCU pull-ups | `GPIOC_PUPDR = 0x410`, nothing drives them; which is which from bootloader 1.6.1's "Unofficial firmware" screen, which labels its left choice *Abort* and its right one *I'll take the risk*: PC5 aborts, PC2 proceeds | high |
| USB OTG FS on PA11/PA12 (AF10), PA10 (ID) pulled up | `GPIOA_AFRH = 0x000A_AA00`; the device enumerates as `1209:53C1` (1.7.1 on) or `534C:0001` (1.3.6 to 1.6.3) | high |
| VBUS sensed on PA9 | 1.5.0 and later set `GCCFG = 0x0009_0000` (`PWRDWN`, `VBUSBSEN`, no `NOVBUSSENS`), so on the silicon their D+ pull-up connects only once VBUS is valid on PA9 (RM0033 §29.5.2, *Powered state*); they work on the device, so VBUS reaches PA9. Not modelled: rsemu's OTG FS takes the B-session as always valid (a cable always in) | medium `[?]`: inferred, no schematic |
| Flash layout: bootloader in sectors 0-1 (32 KiB), firmware from `0x0801_0000` | see *Boot* below | high (observed) |
| Bootloaders set `RDP` level 2 and write-protect sectors 0-1 | `FLASH_OPTCR = 0x0FFC_CCEC` at hand-off | high |

### Boot

A real Model One runs its bootloader from `0x0800_0000`; it checks the
firmware and starts it. wltemu runs the **real bootloader** whenever one is
available, in this order:

1. one the caller supplies (`wallet::open_with`, CLI `WLTEMU_BOOTLOADER=<file>`):
   a 32 KiB bootloader file, or another published firmware image that
   carries one;
2. the one the firmware image itself carries: every release from 1.6.1 on
   contains the bootloader it ships with, verbatim (docs/firmware.md);
3. otherwise **direct boot** (lower fidelity): a stub of ours puts the clocks,
   pins, SPI, RNG and OLED in the state the stock bootloaders were observed to
   hand over in (register snapshot at the hand-off, identical for bootloader
   1.6.1 starting 1.3.6 and 1.12.1 starting 1.14.3), then jumps to the
   firmware. No signature check, no bootloader screens, option bytes left at
   factory values. `diag()` says `boot=DIRECT` on every line.
   `WLTEMU_BOOTLOADER=direct` forces it.

Where the bootloaders expect the firmware (found by placing it one way or
another and seeing which one they start):

| firmware | flash |
|---|---|
| `TRZF` (1.12.1 on) | the image at `0x0801_0000`, vectors at `0x0801_0400` |
| `TRZR` wrapping `TRZF` (1.8.0 to 1.11.2) | the inner `TRZF` image at `0x0801_0000` |
| `TRZR` (up to 1.7.3) | the 256-byte header at `0x0800_8000`, code at `0x0801_0000` |

### Version matrix

All 38 releases on `data.trezor.io` (`releases.json`, 2026-12-05), 10 s of
virtual time each, rsemu 0.0.25 (re-run 2026-12-05; on 0.0.24 the only
difference was 1.8.0 – 1.9.3, blocked by rsemu#107). On 0.0.27 every
release also runs every scenario it supports (*Scenarios* below), 1.8.0 –
1.9.3 included:

| firmware | bootloader | result |
|---|---|---|
| 1.3.6 – 1.4.2 | none carried: direct boot, or 1.4.0 supplied | home screen ("Go to mytrezor.com"); identical picture both ways. USB `534C:0001` enumerates (rsemu 0.0.28: `DCTL` resets clear on the F2/F4, rsemu#157) |
| 1.5.0 – 1.6.0 | direct boot, or 1.4.0 supplied | home screen, USB `534C:0001` enumerates |
| 1.6.1 | 1.4.0 (carried) | home screen, USB enumerates |
| 1.6.2 – 1.7.3 | 1.5.0, 1.5.1, 1.6.0, 1.6.1 (carried) | home screen, USB enumerates |
| 1.8.0 – 1.14.3 | 1.8.0, 1.10.0, 1.11.0, 1.12.1 (carried) | home screen ("Go to trezor.io/start"), USB `1209:53C1` enumerates |

Direct boot of 1.6.1 and later stops at the firmware's own "Unknown
bootloader detected" screen: those releases check the bootloader. That is the
device's behaviour, and it is why direct boot is only the fallback for the
releases that carry no bootloader.

Speed: about ×0.2–×0.5 of real time natively, one run at a time (1.14.3
reaches its home screen after ~3 s of virtual time, ~20 s of host time;
1.3.6 runs 3 s in ~6 s).

### What is modelled, and what is not

- Frame (SSD1306 on SPI1), the two buttons (`left`, `right`), the RNG's
  entropy meter (`rng`), `diag()` (core registers, boot mode and bootloader
  version, USB state).
- USB: the shared host (`wallet/usb.rs`) enumerates the OTG FS device
  (reset, device descriptor, `SET_ADDRESS`, configuration,
  `SET_CONFIGURATION`) and then moves 64-byte packets on the first IN/OUT
  endpoints through `usb_send`/`usb_take`; `usb_ready` says when it is
  configured. The Trezor wire protocol on top runs end to end: trezorctl
  drives the stock firmware through the UDP bridge (*Scenarios* below).
- The option bytes are rsemu's (`eflash.options`, the factory values, and
  what `OPTCR` programs since). Not modelled: VBUS sensing, the bootloader's write protection as the MPU enforces it
  (rsemu's MPU is used as is, not checked against this firmware).

### Scenarios: real work, end to end

`scenarios/trezor-t1b1/` (README there; plan for every wallet in
docs/scenarios.md). Stock firmware and its stock bootloader, with wltemu as
the host: the wire protocol spoken natively (`trezor` steps, *Wire
protocol* below), the buttons pressed by the script, the OLED read with a
learned glyph font, and every result checked by code that is not Trezor's:
the `btc` steps (BIP-39/32, addresses, script verification and secp256k1,
from the outscript crate), offline. No host tool is installed.

On 1.14.3 (2026-12-06, rsemu 0.0.26, `seed 1`; the same on 0.0.27):

| scenario | result | what was checked |
|---|---|---|
| `onboarding.wlt` | **pass** | `ResetDevice` generated a seed on the device; both passes of the 12 words read off the OLED agree; a valid BIP-39 mnemonic deriving the `m/44h/0h/0h/0/0` address the device reports |
| `restore.wlt` | **pass** | "abandon ×11 about" through the matrix recovery (`trezor matrix`, each grid read and answered); the BIP-84/BIP-44 vector addresses shown and confirmed on the OLED; the zpub derived again |
| `passphrase.wlt` | **pass** | "enable passphrase protection?" confirmed on the device; `TREZOR` sent on `PassphraseRequest`; the address is the one BIP-39's seed for it derives |
| `sign-btc.wlt` | **pass** | a P2WPKH spend from a made-up previous transaction (never broadcast); the output address and amount, the total and the fee read on the OLED and confirmed; the input verified against the spent output (Bitcoin Core's script rules, BIP-143, ECDSA), the outputs compared |
| `sign-message.wlt` | **pass** | the signature verified by public-key recovery against the address |

Across all 38 releases (`wltemu matrix --versions all`, rsemu 0.0.28,
2026-12-07, `--jobs 4`, 2079 s of wall time with the prefix cache; each
release on the bootloader it carries, 1.3.6–1.6.0 by direct boot; the
same table as on 0.0.27):

| scenario | passes | fails, and why |
|---|---|---|
| `sign-message.wlt` | **all 38** (1.3.6 – 1.14.3) | — |
| `onboarding.wlt` | **all 38** (1.3.6 – 1.14.3) | — |
| `restore.wlt` | 1.6.0 – 1.14.3 (31) | 1.3.6 – 1.5.2: no native segwit. 1.5.x never shows the BIP-84 address; 1.3.6 – 1.4.2 show the P2PKH address of the `m/84h/0h/0h/0/0` key (with its QR code) |
| `passphrase.wlt` | 1.6.0 – 1.14.3 (31) | 1.5.x: `Failure: Can't encode address` (BIP-84); 1.3.6 – 1.4.2 answer the P2PKH address of the key, which wltemu's BIP-84 derivation rejects |
| `sign-btc.wlt` | 1.6.0 – 1.14.3 (31) | 1.5.x: `Can't encode address` for the P2WPKH input's address; 1.3.6 – 1.4.2 take the P2WPKH `SignTx` and stay on "Signing transaction" |

**Re-run on rsemu 0.0.30** (2026-12-10, `--jobs 6`, the prefix cache on,
1919 s of wall time on a heavily loaded host). The manifest now lists 39
releases: 1.15.0 is new. **174 of 195 pass**:

- `onboarding.wlt` and `sign-message.wlt`: all 39;
- `restore.wlt`, `passphrase.wlt` and `sign-btc.wlt`: 1.6.0 – 1.15.0
  (32 each);
- the 21 failures are the 1.3.6 – 1.5.2 rows of the table above, for the
  same reasons.

1.15.0 needed nothing new. The font needed no new glyph.

**Re-run on rsemu 0.0.31** (2026-12-10, `--versions all --jobs 3`, the
prefix cache on, 2501 s of wall time): **174 of 195 pass**, the same 21
failures (1.3.6 – 1.5.2's restore, passphrase and sign-btc, for the
reasons in the table above). No glyph was missing.

**Re-run on rsemu 0.0.33** (2026-12-13, its clock-tree change, `--versions
all --jobs 3`, the prefix cache on, 2835 s of wall time on a loaded host):
**174 of 195 pass**, the same 21 failures. No glyph was missing.

**Re-run on the rsemu 0.2 crates** (2026-12-14, master `57e7ac3`,
`--versions all --jobs 3`, 2665 s): **174 of 195 pass**, the same 21
failures (1.3.6 – 1.5.2, no native segwit).

Every failure is the release's own lack of native segwit (BIP-84
addresses, P2WPKH spends), a device behaviour, not the emulator's. On
0.0.28 1.3.6 – 1.4.2 connect with no help from wltemu (rsemu#157, below).
Five runs first failed on glyphs only (the 1.3.6 – 1.4.2 onboarding's
large capitals `M` and `P`, 1.6.0's address `K` and `Y`: the font had
lost them again, *glyph font* below) and pass with them learned.
(0.0.26 to 0.0.27: 1.3.6 – 1.4.2 began to run everything they can, and
1.6.0's restore passed.)

Screens that differ between releases are handled in the scenarios: the
recovery's "recover the device?" (1.6.1+), "create a new wallet?" (1.7+),
the fee screen's wording (1.12+), the backup word drawn on a bar (1.10+),
large on the panel (1.6 – 1.9) or in capitals (1.3.6 – 1.5.x), and the
scrambled-words recovery of 1.3.6 – 1.4.2, which have no matrix recovery:
the device names each word to type, a decoy ("Please enter the word victory
on your computer") or a real one by its place ("the 12th word of your
mnemonic"), and `trezor matrix` types it.

The glyph font these runs used (`~/.local/share/wltemu/glyphs/
trezor-t1b1.glyphs`, 192 templates on 2026-12-07) was rebuilt on 2026-12-06: the one the
previous matrix was learned into lived in a deleted worktree, and the copy
left lacked the address font's `0 8 9 g q j K Y` and the large faces of
1.3.6 – 1.9. A font is not in the repository (CLAUDE.md); the README says
how to learn one.

What the scenarios found about the emulation: nothing wrong on the Model
One. USB enumeration, the interrupt endpoints, the TRNG, flash storage
(settings, the seed, passphrase protection surviving across commands) and
the OLED all behaved as the firmware and the host expect, through flows of
several hundred USB packets. On rsemu 0.0.25 screen swipes ran about 60×
slower than real time (a scheduler round per SCK half-period, rsemu#124);
since 0.0.26 a wired SPI frame is one event and swipes cost no more than
other screens. The Model One now runs at about ×0.46 (1.13.1, 10 virtual
seconds in 21.9 s), all of it instruction execution, a quarter of that in
the interpreter's MPU check (rsemu#127).

### Workarounds in wltemu

None since rsemu 0.0.28. Until then a STOP-GAP stood in for **rsemu#157**:
rsemu's `dwc2` brought `DCTL` out of reset with `SDIS` set, where RM0033
Rev 10 (`OTG_FS_DCTL`, p. 1001) and RM0090 Rev 23 give it the reset value
`0x0000_0000`: on an F2/F4 the device is soft-connected as soon as it is in
device mode. Firmware 1.5.0 and later clear `SDIS` themselves; 1.3.6 to
1.4.2 never do (they leave `GUSBCFG = 0x4000_3E40`, `GCCFG = 0` and
`DCTL = 0x2` after their USB init), and so never connected; the board
cleared the bit once. rsemu 0.0.28's `f4` variant resets it clear, and
1.3.6 enumerates with nothing done here (checked 2026-12-07).

Everything else is rsemu's since 0.0.25: the option bytes (#94), the `gnd`
rail the buttons are wired from (#96), `SET_ADDRESS` taking effect after
its status stage on the `f4` `dwc2` (#98), and the F2 flash stalling an
access during a program (#107).

## Model T (T2T1)

`machines/trezor-t2t1.board` on rsemu's `stm32f427`; `src/wallet/trezor/t2.rs`
(machine builder in `trezor/board.rs`, byte-capable stub in `trezor/direct.rs`).

**Status: runs.** Every release tried reaches its home screen through the
stock bootloader the manifest names (2.0.10 to 2.13.1; 2.0.5 with bootloader
2.1.0) and draws on the RNG. USB enumerates (`1209:53c1`, the shared host in
`trezor/usb.rs`, as on the Model One) and the touch screen drives the UI: on
2.13.1, `Initialize` answers `Features`, `ResetDevice` puts up "Create
wallet" (a `ButtonRequest`), and a tap on CREATE WALLET starts it
("Processing… Done"), a tap on the cancel button answers `Failure`
("Cancelled"); 2.3.6 does the same. `cargo test` boots a synthetic image
through the stub; with `WLTEMU_T2T1_BIN` and `WLTEMU_T2T1_BOOTLOADER` it
checks a release's home screen and that cancel round trip.

For the trezorctl scenarios (onboarding, restore, passphrase, signing), the
board offers what the Model One does: `Wallet::usb_send`/`usb_take` move
64-byte packets on the firmware's first IN/OUT endpoints (the interface
trezorlib's transports frame), and `InputEvent::Touch` in display pixels. A
UDP bridge needs nothing Model-T-specific. Taps must last about 100 ms of
virtual time (the controller reports every 16 ms).

Through the UDP bridge (2.13.1, bootloader 2.1.16, `bootloader auto` in a
scenario): trezorctl 0.20.2 connects and `get-features` answers; `device
setup` runs to the end of wallet creation: after the CREATE WALLET tap the
device shows "Processing… Done" and **does** send `EntropyRequest`, about
10 s of virtual time later; with trezorctl's default entropy check, each
`EntropyCheckReady` round costs another ~35 s of "Processing" (so `-e 0`
in scenarios). "Wallet created successfully / BACK UP" follows, ~50 s after
the tap. Black-box profile of that "Processing" (`WLTEMU_PROFILE=1 wltemu
script`, PC sampled with the `diag` step): 56 of 60 PC samples sat in one
loop that polls GPIOD (1.57 M reads: PD12, the TE stand-in, `wltemu.square`
at 60 Hz), while the FMC saw about two full-screen redraws a second.

**Re-measured on rsemu 0.0.27** (2.13.1, bootloader 2.1.16, `seed 1`,
wltemu's own `trezor` steps, 2026-12-06): it is gone. The CREATE WALLET tap
to `EntropyRequest` takes **3.6 s** of virtual time (was ~10 s), an
`EntropyAck` to `EntropyCheckReady` **2.9 s** (was ~35 s; each
`GetPublicKey` of the check 90 ms), and "Wallet created successfully"
is up within 2 s of the last `EntropyAck`: ~5.6 s from the tap with no
entropy check, ~9.6 s with one round (was ~50 s). 36 PC samples over the
first 3.6 s spread over a dozen blocks, a third of them in one, no longer
one GPIOD poll. What changed between the two measurements is the TE line:
the 60 Hz `wltemu.square` stand-in then, the ST7789's own TE (59.3 Hz at its
reset timing, ST7789VW §9.2.18) since rsemu 0.0.25; so the slow
"Processing" was most likely the stand-in's, not the firmware's (whether
the device's own "Processing" takes as long is not measured). These were
7 % slow against the device: the firmware programs 180 MHz and the core
ran at 168 MHz until rsemu 0.0.28 (*Board facts*, rsemu#153); not
re-measured since.

### Model T scenarios

`scenarios/trezor-t2t1/` (README there). Native, as the Model One's: wltemu
is the host (`trezor` steps), the stock bootloader each release names
(`bootloader auto`; for 2.1.1–2.5.3, which name none, the one 2.6.0 names,
2.1.0; for 2.8.1 and 2.0.5–2.0.9, which name the unpublished 2.1.6 and
2.0.0, 2.7.2's 2.1.4 and 2.0.10's 2.0.2), the touch screen tapped, swiped and held, the TFT read with a
learned font, and every result checked by code that is not Trezor's
(`btc` steps: BIP-39/32, addresses, Bitcoin Core's script rules with the
BIP-143 sighash, and secp256k1, from the outscript crate; offline).

On 2.13.1 (2026-12-06, rsemu 0.0.26, `seed 1`):

| scenario | result | virtual time | what was checked |
|---|---|---|---|
| `onboarding.wlt` | **pass** | 27.0 s | `ResetDevice`; the 12 words read off three swiped pages; HOLD TO CONFIRM; the three backup-check questions read and answered; the words are a valid BIP-39 mnemonic deriving the `m/84h/0h/0h/0/0` address the device reports |
| `restore.wlt` | **pass** | 74.5 s | "abandon ×11 about" typed on the device's multi-tap keyboard; the BIP-84/BIP-44 vector addresses and the BIP-84 account key, derived again by wltemu |
| `passphrase.wlt` | **pass** | 76.8 s | "Turn on passphrase protection?" confirmed by touch; `TREZOR` sent from the host; "PASSPHRASE WALLET: The next screen shows your passphrase", then "CONFIRM PASSPHRASE: TREZOR" read and confirmed; the address is BIP-39's for that passphrase (`bc1qv5rmq0kt9yz3pm36wvzct7p3x6mtgehjul0feu`) |
| `sign-message.wlt` | **pass** | 77.9 s | "SIGNING ADDRESS" with `1LqBGSKu…` and "CONFIRM MESSAGE" with the message read; HOLD TO CONFIRM; the signature recovers to the address |
| `sign-btc.wlt` | **pass** | 84.6 s | "RECIPIENT #1" (the address), "AMOUNT #1: 0.0009 BTC", "SUMMARY: Total amount 0.00091 BTC, Including fee 0.00001 BTC" read; HOLD TO CONFIRM; the session answered every `TxRequest`; the input verifies against the spent output (Bitcoin Core's script rules, BIP-143), the outputs match |

Across releases (`wltemu matrix --versions all --jobs 4`, every scenario
on each release with its own bootloader; rsemu 0.0.28, all 50 releases in
the manifest, the prefix cache on; last run in full 2026-12-08, after the
boardloader stand-in started leaving SysTick running):

| firmware | bootloader | onboarding | restore | passphrase | sign-message | sign-btc |
|---|---|---|---|---|---|---|
| 2.8.7 – 2.13.1 (17 releases) | 2.1.8 / 2.1.16 | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.6.3 – 2.7.2 (4) | 2.1.4 | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.6.0 | 2.1.0 | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.1.4 – 2.5.3 (19) | 2.1.0 (2.6.0's) | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.1.1 | 2.1.0 (2.6.0's) | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.0.10, 2.1.0 | 2.0.2, 2.0.3 | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.8.1 | 2.1.4 (2.7.2's; 2.1.6 is not published) | **pass** | **pass** | **pass** | **pass** | **pass** |
| 2.0.5 – 2.0.9 | 2.0.2 (2.0.10's; 2.0.0 is not published) | **pass** | **pass** | **pass** | **pass** | **pass** |

**Re-run on rsemu 0.0.30** (2026-12-10, `wltemu matrix --versions all`,
`--jobs 7`, the prefix cache on, 3465 s of wall time on a loaded host).
**206 of the 250 pass** in that run. All 44 failures were glyphs the font
could not read:

- the font in `~/.local/share/wltemu/glyphs` was a copy from 2026-12-06
  and lacked what the 2026-12-08 runs had learned;
- the older UI's "1." markers, "Select word N" digits and answer words,
  "Where do you want to" and 2.6.0's renderings were among them.

With those learned (from each run's `final.png`, 43 glyphs) every failing
run was re-run and passed:

- onboarding on 2.0.5 – 2.5.3 (27 releases);
- passphrase on 2.0.5 – 2.1.8 (12);
- all five on 2.6.0.

So **all five pass on all 50 releases** on 0.0.30, with the 2.0.2 / 2.0.3
bootloaders and the borrowed ones as before. One change to the font's
`space`, 6 rather than 5 (README, *Learning the font*): the older UI's
word face leaves 5 columns after a `j`, which read "just" as "j ust". No
failure pointed at the emulation.

**Re-run on rsemu 0.0.31** (2026-12-10, `--versions all --jobs 3`, the
prefix cache on, 5747 s of wall time on a shared host): **250 of 250
pass** in one matrix run, every scenario on every release, the font
untouched since 0.0.30.

**Re-run on rsemu 0.0.32** (2026-12-10, the boardloader stand-in now
entering the bootloader with `FAULTMASK` set, *Direct boot of 2.4+*;
`--versions all --jobs 3`, an empty prefix cache, 5496 s of wall time):
**250 of 250 pass** in one matrix run.

**Re-run on rsemu 0.0.33** (2026-12-13, its clock-tree change;
`--versions all --jobs 3`, the prefix cache on, 5610 s of wall time on a
loaded host): **250 of 250 pass** in one matrix run.

**Re-run on the rsemu 0.2 crates** (2026-12-14, `--versions all --jobs
3`, 6071 s): **250 of 250 pass** in one matrix run.

**2026-12-09** (rsemu 0.0.29, `bootloader auto` now borrowing for the
unpublished 2.0.0 and 2.1.6, docs/firmware.md): 2.8.1, 5 of 5; 2.0.5 –
2.0.9, 13 of 25, the onboarding passing on all five and everything on
2.0.8 and 2.0.9. 2.8.1 left 2.1.4 in place (*Firmware that installs its
own bootloader*).

**2.0.5 – 2.0.7** (2026-12-09, black-box): their "13th word" was the
scenario's doing. They put up no "Recover wallet?" confirmation:
`RecoveryDevice` goes straight to "Device recovery / Number of words?"
(12, 18, 24; `ButtonRequest` `MnemonicWordCount`), whatever
`word_count` says, and the restore's tap on the confirm button's place
landed on "24". The restore now taps the confirmation only when the word
count is not already up, then "12". Their transaction summary reads
"Total amount: 0.0009 BTC / including fee: 0.00001 BTC": the amount sent
without the fee where 2.0.8 and later show 0.00091 BTC (the change, 0.00009
BTC, is left out in both); `sign-btc.wlt` accepts either and checks the
fee, and the signed transaction verifies. With both: 2.0.5 – 2.0.7, 12 of
12 (restore, passphrase, sign-message, sign-btc; `--jobs 3`, rsemu
0.0.29), and the restore and sign-btc re-run on 2.0.8, 2.1.1, 2.4.3, 2.6.4
and 2.13.1, 10 of 10 (the onboarding, which the change does not touch,
passed on them before).

**220 of the 220 runs on the 44 runnable releases pass** in one run of
all 250 (2026-12-08, 2997 s of wall time on a shared host, `--jobs 4`;
the 30 others are the six releases whose bootloader is not published):
the SysTick change moved nothing. The first full run (2026-12-07, before
2.0.10, 2.1.0 and 2.1.1 ran) passed 205 of 205 on 41 releases. Before
passing, some needed the scenarios or the font, not the emulation:

- **2.1.4, 2.1.5** (never run before): the backup is "Recovery seed", four
  words a page over three pages with Hold To Confirm on the third, and the
  passphrase question reads "Where to enter your passphrase?"; both now
  followed. 2.1.1 shows the words straight after BACK UP (followed too).
- **2.0.10, 2.1.0, 2.1.1** (2026-12-08; 2.0.10 and 2.1.0 first ran once
  the stand-in left SysTick running, *Version matrix*): the word count
  comes up at once under "Device recovery" and the keyboard straight after
  it ("Type the 1st word:", no "Enter recovery seed"); the backup check is
  two words typed on that keyboard ("Type the Nth word:"), each completed
  into a green box and taken by a second tap; on 2.0.10 the passphrase
  setting's screen stays up a while after `Success`. All followed: 15 of 15
  pass, and a re-run of 2.1.1, 2.1.8, 2.3.6, 2.6.4, 2.8.10, 2.9.4 and 2.11.1
  (35 of 35) and of onboarding and passphrase on 2.1.4, 2.5.3 and 2.13.1
  checked the older releases did not move.
- **2.3.0, 2.3.1, 2.6.0**: digits and bold-face titles ("Type word N of
  12", whose `Ty` touch) the font lacked; learned.
- **2.9.4's sign-btc** stopped on "INTERNAL ERROR / UF @ 0x081A9C2C": a
  UsageFault (`CFSR.UNDEFINSTR`) on a `udf #254`, when the CONFIRM on the
  amount landed 300 ms after that screen settled (not 50, 150, 300, 500 or
  700 ms later). **An emulator fault, not the firmware's** (2026-12-08,
  from the image's code): the `udf` is the trap of the check at
  `0x081a9ba8` (`s0 < 0` or `s0 > 45.0`; a NaN passes it), whose only
  caller is the arc rasteriser at `0x081a9910` (eight octants of 45°, the
  angles normalised by `fmodf(fmodf(x, 360) + 360, 360)`). Every value it
  checks is 0, 45, or an angle minus the octant's start that compares
  (`vcmp`, `vmrs`, branch) have put strictly inside the octant, so no
  input reaches the `udf` on a real FPU: the core handed that code
  compare flags it did not compute, with USB interrupts arriving (the tap
  starts "Loading transaction" while the host's `TxAck`s come in).
  [rsemu#206](https://github.com/rsemu/rsemu/issues/206), fixed in rsemu
  0.0.29 (d1018399): on exception entry with `FPCCR.ASPEN` set the v7-M
  core loaded `FPSCR` from `FPDSCR` at once, where the architecture loads
  it at the handler's first FP instruction, after the lazy push (DDI 0403E
  B1.5.7). With lazy stacking an ISR that used no FP (the USB one) returned
  to the interrupted code with `FPDSCR`'s `FPSCR`, NZCV `0000`, between its
  `vcmp` and its `vmrs`; `bls` taken, the trap reached. The scenario's
  100 ms wait before that tap is gone with it. On 0.0.29, 2026-12-08:
  `sign-btc.wlt` on 2.9.4 as it stands and with the tap moved 0 to 400 ms
  after the settle in 10 ms steps (the original instant, 0 ms, among them),
  **42 of 42 pass** (`wltemu matrix --versions 2.9.4`, the prefix cache
  on). The instant had already moved with the stand-in's SysTick (a 41-run
  sweep on 0.0.28 never trapped either), so the sweep shows nothing
  regressed rather than reproducing the old fault; the fix itself is
  checked by rsemu's own conformance program, which takes an interrupt
  exactly between a `vcmp` and its `vmrs`.

Earlier, on rsemu 0.0.27: re-run 2026-12-06 (later the same day) on 2.1.8, 2.3.6, 2.4.3, 2.5.3, 2.6.4,
2.8.10 and 2.13.1: all five scenarios pass on all seven, onboarding before
2.6 included. The glyph font had stopped reading most 2.6+ screens (the
TFT's text is anti-aliased, so a letter is a slightly different bitmap from
one screen to the next, and the exact-match reader only knows the screens
it was taught on); the missing screens were learned again.

Re-run 2026-12-06 with `checkpoint restored` at the end of
`recover-abandon.inc` (docs/automation.md, *Prefix states*): all five on
the twelve releases of the table, `wltemu matrix --jobs 4`, 60 of 60 pass
with no prefix cache, with an empty one and with it filled. Wall time 1615
s, 895 s and 459 s (the runs shared the host with other work, the no-cache
ones with more of it, so the ratios are rough); filled, the onboarding
(which shares no prefix) is most of what is left.

2.5.3 joins 2.4.3 since rsemu 0.0.27 (`RAMCTRL.ENDIAN`, below).
The passphrase scenario's pre-2.3 branch now keys on "Where do you want"
(2.6.4 – 2.8.10 show "Please enter your passphrase." while they wait for
the host, which the old condition took for the pre-2.3 question). On
2.13.1 the virtual times are those of the 0.0.26 table above, except the
passphrase's 77.6 s (was 76.8 s).

What differs, and how the scenarios follow it (each a `repeat 1` /
`break if not <screen>` block, an if):

- **2.6 and 2.7** draw the same screens as 2.8+ in other renderings of the
  fonts (learned separately) and have one backup-intro screen fewer.
- **Before 2.6** (the older UI): recovery asks "Select number of words"
  with a Select button before the choice, "Enter recovery seed" before the
  keyboard, and a tapped suggestion completes the word in a green box
  that takes a second tap; the passphrase is shown as "Hidden wallet: Use
  this passphrase? TREZOR"; a message is shown as "Sign BTC message" (2.4.3
  shows "Confirm address:", then "Confirm message:"; 2.3 and 2.1 show
  only the message);
  "Confirm sending: 0.0009 BTC to" and the address on one screen, then
  "Confirm transaction" with the total and the fee (Hold to confirm).
- **Before 2.3** the device asks "Where do you want to enter your
  passphrase?" (Device / Host). After a host `PassphraseAck` it sends a
  message the 2.13.1 schema lacks, wire id 77 with 64 bytes, and waits
  until the host answers wire id 78 (sent empty: `trezor send "#78"`, by
  analogy with the request/ack pairs 41/42 and 26/27); then the address.
- **Onboarding before 2.6**: "New wallet created successfully!" (Skip /
  Back up), a "Never make a digital copy" caution, then the 12 words on
  four swiped pages (2, 4, 4, 2 words) under an animated "Swipe" hint that
  never settles: the scenario waits for each page's first number instead
  of `settle`; the last page holds "I wrote down all 12 words in order"
  and its Hold to confirm. The check is "Check seed: Select word N of 12"
  with three answers on grey buttons, then "Your backup is done".
- **2.5.3** drew every screen with its colours wrong on rsemu 0.0.26,
  consistently with RGB565 pixels byte-swapped (the red cancel button
  blue, the green confirm button dark red: `0xF800` read as `0x00F8`,
  `0x0560` as `0x6005`), from the first recovery screen on. The cause was
  the ST7789's `RAMCTRL` (`B0h`) `ENDIAN` bit, "Little Endian (LSB first)"
  on the 8-bit 65K interface (ST7789VW §9.2.1): 2.5 sets it and sends its
  pixels low byte first, and rsemu recorded `B0h` as inert. rsemu 0.0.27
  applies it (rsemu#150): 2.5.3's "Recovery mode" screen now has the
  layout and the red and green buttons of 2.4.3's (checked 2026-12-06).

### Boot

Two paths, chosen by the bootloader given (`WLTEMU_BOOTLOADER`, or
`wallet::open_with`):

1. **Stock bootloader** (`bootloader-t2t1-<v>.bin`, docs/firmware.md): it
   goes in sector 5 (`0x08020000`, vectors after its 0x400-byte header) and
   checks and starts the firmware itself. The boardloader is not published,
   so sector 0 holds our stub, which leaves the state bootloaders 2.0.2–2.1.16
   were seen to need (`t2::boardloader_handoff`: clocks, FMC pins and NE1,
   the panel awake, the FPU on, SysTick running) and enters the bootloader
   with `FAULTMASK` set, as the bootloader enters the firmware (*Direct
   boot of 2.4+*, below). Lower fidelity in the boardloader only.
2. **Direct boot** (no bootloader given): the stub enters the firmware with
   `t2::HANDOFF`, the same table, and `FAULTMASK` set. No signature check,
   no bootloader screens; 2.0.5 – 2.5.3 reach their home screens, 2.6+
   stop on "Invalid bootloader header" (they check the bootloader, and
   sector 5 is erased). `diag` names the path on every line.

The OTP must program: the bootloader and firmware keep monotonic version
counters there (the bootloader's in block 2), and an unwritable erased OTP
reads as "Firmware downgrade protection" to the firmware.

### Version matrix (7 s of virtual time each)

Re-run on rsemu 0.0.25 (2026-12-05), same results. With the bootloader,
every firmware row also reaches USB configured. The real TE output needed one
change in the boardloader stand-in: bootloaders 2.1.4 and 2.1.8 wait on TE
without sending `TEON` themselves, so with no pulse (an ST7789 drives TE
only after `TEON`, §9.1.27) they stayed on a black screen. The stand-in now
sends `TEON` (TEM = 0) after `SLPOUT`, as the real boardloader presumably
does [?].

| firmware | bootloader (manifest) | result |
|---|---|---|
| 2.0.5 | 2.1.0 (2.0.0 not published) | home screen |
| 2.0.5 | 2.0.2, 2.0.3 | stayed in the bootloader, black screen, until the stand-in left SysTick running (below); now the home screen, as 2.0.10 on 2.0.2 and 2.1.0 on 2.0.3 |
| 2.1.8 | 2.1.0 | home screen |
| 2.3.6, 2.4.3, 2.5.3, 2.6.4, 2.7.0 | 2.1.4 | home screen |
| 2.8.10, 2.9.4 | 2.1.8 | home screen |
| 2.11.1, 2.12.5, 2.13.1 | 2.1.16 | home screen ("NO USB CONNECTION") |
| 2.0.5 – 2.5.3 | direct | home screen (2.4 – 2.5 since 2026-12-10: "drbg_initialized" fatal from the first SysTick tick before the stub left `FAULTMASK` set, below) |
| 2.6 – 2.13 | direct | "Invalid bootloader header" (sector 5 is erased) |

**Bootloaders 2.0.2 and 2.0.3: SysTick** (found 2026-12-08, rsemu 0.0.28).
With the clock tree as the stand-in leaves it, a PC profile of 2.0.3 put
all samples in two blocks (`0x0802afc0`, `0x0802b000`) touching no
peripheral at all: from the image's code, a delay that reads a tick count
in CCM RAM (`0x100009f4`) until it has moved on by the delay, and the one
code that increments it is the handler in the vector table's SysTick slot.
Neither 2.0.2 nor 2.0.3 holds a literal in `0xe000e010`–`0xe000e01f`, so
neither programs SysTick: the boardloader must leave it running [?]
(2.1.0 holds none either, but did not wait on the tick before starting
the firmware), as the Safe 3 rev. A's bootloader 2.1.4 was found to need
(`t2b1::handoff`). The stand-in now leaves it at 1 ms of the 168 MHz core
(the last step, so no tick lands in the stub), and both bootloaders draw
their screen, check the firmware and start it. Bootloaders that program
SysTick themselves overwrite it.

Re-checked on rsemu 0.0.30 (2026-12-10): 2.0.10 on 2.0.2 and 2.1.0 on
2.0.3 leave the bootloader and run the firmware within 6 s (PC profile in
`0x0806xxxx`–`0x0807xxxx`, the USB core programmed). The black screen,
with its loop polling RCC, PWR and the flash interface, is the state
before the stand-in left SysTick running. The matrix below has them pass.

**Direct boot of 2.4+** (2026-12-10). SysTick does not explain
"drbg_initialized". With `WLTEMU_EXC=1` the diagnostics show SysTick's
CSR and reload and PRIMASK. Bootloader 2.1.4 hands 2.4.3 a SysTick that
is running with its interrupt on (`CSR` = `0x7`, reload 179 999) and
PRIMASK clear, and 2.4.3 runs on it. The stub hands over the same apart
from the reload (167 999), and 2.4.3 stops on "FATAL ERROR: expr:
drbg_initialized, file: embed/trezorhal/random_delays.c:82, func:
drbg_generate". With SysTick left off (tried, not kept), 2.4.3 runs no
fatal but waits for good on a black screen in its first delay. So the
bootloader leaves something else the firmware relies on, not found
[?]. Direct boot is a fallback; with a bootloader these releases boot.

Narrowed on rsemu 0.0.31 (2026-12-10), black-box:

- **It is a start-up race with the first SysTick interrupt.** With the
  stub's first SysTick period stretched to `0xFFFFFF` (about 100 ms;
  tried, not kept: the firmware never reprograms SysTick, so its ticks
  then stay 100 ms long) 2.4.3 shows no fatal and runs on into its delays.
  With SysTick configured but off (`CSR` = 0) it waits in its first delay
  for good (`CSR` stays 0: the firmware never enables SysTick itself).
- **The bootloader reprograms SysTick for the firmware.** Bootloader
  2.1.4 runs with a reload of 179 999 (its 180 MHz) and the firmware's
  reset handler starts with 167 999 already there (`WLTEMU_EXC` at 1850 ms
  of `bootloader-t2t1-2.1.4.bin` + 2.4.3), the value the stub leaves; so
  the bootloader rewrites it before the jump, and its first tick lands
  late enough.
- **Not RAM contents:** CCM (`0x10000000`, 64 KiB) or SRAM (`0x20000000`,
  192 KiB) filled with `0xFF` before the run (a debugger's write; tried,
  not kept) gives the same fatal, so the firmware does not depend on
  something the bootloader leaves in memory.

- **The jump itself** (`WLTEMU_STEP` from 1840 ms with
  `WLTEMU_STEP_PC=08077eac`, the firmware's reset handler, which prints
  the last 64 instructions before the PC gets there): bootloader 2.1.4
  zeroes SRAM up to `0x20030000` word by word, clears the registers, loads
  the firmware's SP, writes `VTOR` and branches. At that instant SysTick
  runs with its interrupt on (`CSR` = `0x10007`, reload 167 999), PRIMASK
  and BASEPRI are clear, the SysTick priority is 0: what the stub leaves,
  but for `CONTROL.FPCA` (set, from the bootloader's own FP use) and the
  PLL's dividers (`PLLCFGR` = `0x27402A04`, M = 4, N = 168, the same
  168 MHz as the stub's M = 8, N = 336) and SYSCFG's clock
  (`RCC_APB2ENR` = `0x4000`). The stub with the bootloader's `PLLCFGR`, or
  with SYSCFG clocked (each tried, not kept), still stops on the fatal.

**Found (2026-12-10, rsemu 0.0.32): `FAULTMASK`.** From the image's code
and black-box. `WLTEMU_STEP=0 WLTEMU_STEP_PC=08093f9c` (the fatal-error
function of 2.4.3) on direct boot shows where the race is: the first
SysTick interrupt lands while the firmware's reset handler (`0x08077EAC`)
is still zeroing SRAM (at `0x2000B568`), before it copies `.data`. The
SysTick handler (`0x08095500`) calls the random-delay routine
(`0x08095394`), which reads a flag at `0x20000030`: `0xAAAAAAAA` in the
image's initialised data (delays off), but still 0 then, so it draws a
random delay, and the DRBG is not initialised yet: the fatal. The reset
handler ends its RAM set-up with `cpsie f` (`0x08077ED6`), and bootloader
2.1.4 runs `cpsid f` first thing on its way to the firmware
(`0x0802D8AE`, then the SRAM clear, the registers, SP, `VTOR` and the
branch at `0x0802D8FC`; its other two exits, `0x0802D900` and
`0x0802D95E`, start the same way). So the firmware starts with
`FAULTMASK` = 1, which raises the execution priority to -1 and keeps
every exception with a configurable priority (SysTick's included)
pending (ARMv7-M ARM DDI 0403E §B1.4.3, PM0214 §2.1.3) until that
`cpsie f`, when `.data` is in place; the tick then taken finds delays off.
The step trace's 64 instructions before the jump started after the
`cpsid f`, and `WLTEMU_EXC` shows PRIMASK and BASEPRI, not `FAULTMASK`,
which is why round 3 saw no difference. Every Model T and Safe 3
bootloader seen ends its own reset handler with `cpsie f` too (2.0.2 –
2.1.16, the Safe 3's 2.1.10 – 2.1.18), and the Safe 5's 2.1.9, so the
boardloader enters them the same way [?]. The stub now does too
(`direct::image_masked`: `cpsid f` before the jump): 2.4.3 and 2.5.3
reach their home screens on direct boot (2.5.3 enumerates on USB), and
the stub is that much closer to what the bootloader hands over. Not a
fudge: no timing changed, and SysTick is as the bootloader leaves it.
Still different from the bootloader's hand-over: `CONTROL.FPCA` (set by
the bootloader's own FP use; the firmware's first FP instruction sets
it anyway) and the PLL's dividers (same 168 MHz).

### Board facts and how each was established

All black-box, from published images running here (MMIO profiles, register
dumps, the PC and fault registers, and what the firmware draws):

| fact | evidence |
|---|---|
| The image goes at `0x08040000` (vendor header), vector table at `+0x1600` | absolute pointers in the code land on strings at the file offset that base implies; the reset vector falls in the code |
| Only the first 768 KiB go there; the rest at `0x08120000` (bank 2, sector 17) | in 2.13.1, 10048 pointers into bank 2 land on a string start with this split, 401 contiguous or with any other gap; without it 2.3.6 dereferences erased flash and 2.9+ take MemManage faults in bank 2 |
| Panel: ST7789V-class on FMC NE1, 8-bit, D/CX on A16 | the firmware's `BCR1` (`MWID` = 8 bit), its writes at `0x60000000`/`0x60010000`; the picture is right |
| Panel TE on **PD12** [?] | the firmware polls GPIOD before each frame; with a 60 Hz pulse on PD12 it draws, on PD3/6/13 it does not. The pulse is now the ST7789's own TE (rsemu 0.0.25) |
| Touch: FT6x06-class at 0x38 on **I2C1** (PB6/PB7, AF4) | the only I2C it sets up; it writes `G_MODE` (0xA4) = 0 (polling) |
| Touch /INT on **PC4** [?] | input with pull-up; with /INT wired there a touch starts the register reads (2.3.6 polls `IDR` in polling mode; 2.13.1 sets trigger mode and takes the rising edges on EXTI4, `EXTICR2` = PC) |
| microSD on SDIO (PC8–PC12, PD2, AF12) | the pins it configures |
| USB on OTG HS (PB14/PB15) | it clears the HS core's FIFO RAM and configures PB14/PB15 |
| DMA2D in use | the bootloader and later firmware draw through it |
| The core runs at 180 MHz on later releases | 2.13.1 programs SysTick's reload for 180 000 cycles a millisecond and `RCC_PLLCFGR = 0x2F41_5A04` (HSE, M = 4, N = 360, P = 4, Q = 15). since rsemu 0.0.28 the `stm32f427` machine's RCC re-rates the core to what the firmware programs (rsemu#153; before, it stayed at 168 MHz and the firmware's time ran 7 % slow) |
| An 8 MHz HSE crystal | that `PLLCFGR` gives SYSCLK = HSE × 22.5 and the 48 MHz clock (USB, SDIO, RNG: RM0090 §7.2) = HSE × 6 only with HSE = 8 MHz, and 180 MHz is the part's maximum |

### Bootloader mode, and installing firmware

Checked 2026-12-08 on rsemu 0.0.29, every model on its stock bootloader.
Bootloader mode, and a firmware update through it as Trezor Suite does it,
work on all four boards; scenarios `bootloader-update.wlt` in
`scenarios/trezor-t2t1/`, `-t3t1/`, `-t3b1/` and `-t1b1/`.

**The bootloader starts its USB only when asked to.** Entered with a touch
held through power-on, or by `RebootToBootloader` (which 2.13.1 confirms
on its screen, RESTART, then answers `Success "Rebooting"`), the Model T's
bootloader 2.1.16 comes up on its menu, "BOOTLOADER 2.1.16.0 / Firmware
version 2.13.1.0 / INSTALL FIRMWARE", and on that menu its USB is off: no
`Initialize` is answered. Tapping INSTALL FIRMWARE brings up "Waiting for
host..." and only then does it initialize USB OTG HS; the host enumerates
it as `1209:53c0` and `Initialize` answers `Features {bootloader_mode:
true, major_version: 2, minor_version: 1, patch_version: 16, fw_major: 2,
...}`. That is the device's behaviour, not an emulation gap. From the
image's code (bootloader 2.1.16, loaded at `0x08020000`): with a valid
firmware and no command from it, its main function (`0x08026710`) takes
the menu path (`0x080273D0`), whose loop draws the menu (`0x080263D8`)
and calls the USB start (`0x08027656`, which enables `AHB1ENR.OTGHSEN`
and programs the core) only on the INSTALL FIRMWARE choice; the path
that starts USB at once (`0x08027514`) is taken for another boot command
than the one `RebootToBootloader` with no arguments leaves at
`0x10004740` (`0x0FC35A96`, which keeps the menu; the other value main compares
there, `0xFA4A5C8D`, leads to it, presumably what `RebootToBootloader`
with an install command leaves: not tried).
Black-box: on the menu, `RCC_AHB1ENR = 0x0090001F` (OTG HS unclocked) and
the OTG HS registers read zero; after the tap, the host enumerates it. The
Safe 5's bootloader 2.1.16 behaves the same (INSTALL FIRMWARE, then
`1209:53c0`); the Safe 3's starts USB on INSTALL FW (left button, 2.1.16)
or CONNECT (right button, 2.1.18); the Model One's 1.12.1, entered with
both buttons held through power-on, has its USB up at once.

So the earlier finding here ("the bootloader then answers no
`Initialize`") was the menu, not a fault: the previous attempts (a full
machine reset, a host that notices a brief disconnect) could not have
helped. What *is* an emulation gap is what the host sees on the menu
after a `RebootToBootloader` (*Not working yet*: the firmware's USB left
configured by rsemu's core-only reset).

**The upload** (`trezor upload FILE` in a scenario, `Session::start_upload`
in `wltemu::drive::trezor`; the module is `drive::trezor::update`). The
bootloader's messages have wire ids in the firmware's `MessageType`
(`FirmwareErase` 6, `FirmwareUpload` 7, `FirmwareRequest` 8) but no
fields in its schema. Their fields, from the image's code: the nanopb
descriptors of bootloader 2.1.16 at `0x0803A300` (one optional uint32),
`0x0803A2D8` (two required uint32s, the descriptor the bootloader sends
wire type 8 with) and `0x0803A2A8` (a required bytes field read through a
callback, then an optional bytes field of at most 32 bytes); the names
(`length`; `offset`, `length`; `payload`, `hash`) are ours. The
exchange, black-box:

| model (bootloader) | after `FirmwareErase {length}` | then |
|---|---|---|
| Model T (2.1.16), Safe 5 (2.1.16), Safe 3 (2.1.16) | `FirmwareRequest {offset: 0, length: 16384}` at once | each request answered with `FirmwareUpload {payload}` of those bytes: 16384 at 0, 114688 at 16384, then 128 KiB pieces, the last one short (14 for the Model T's 2.13.1, 1634304 bytes). After the first piece (the headers) it shows "UPDATE FIRMWARE / Firmware version 2.13.1.0 / CANCEL / INSTALL" (the Safe 3: X / INSTALL / a fingerprint page, INSTALL the middle choice, both buttons); INSTALL lets it write. `Success` at the end, then it restarts into the new firmware |
| Model One (1.12.1) | "Install new firmware? Never do this without your recovery card!" (Abort / Continue); on Continue, the erase, then `Success` | the whole image in one `FirmwareUpload {payload}` ("INSTALLING ... Please wait"), `Success`, and it starts it |

The session answers both by itself and logs each piece by size
(`FirmwareUpload {payload: "<131072 bytes at 262144>"} (auto)`); the
bootloader's final `Success` or `Failure` reaches the scenario. Results
(2026-12-08): Model T 2.13.0 updated to 2.13.1 (`RebootToBootloader`
path), Safe 5 2.13.0 to 2.13.1, Safe 3 rev. B 2.12.5 to 2.13.0 and Model
One 1.14.2 to 1.14.3 (power-on paths), each then reporting the new version
in `Features`. 2026-12-09: Safe 3 rev. A and rev. B 2.12.5 (bootloader
2.1.16) to 2.13.1, which names 2.1.18 and installs it itself at its first
start (below); `bootloader-update.wlt` in `scenarios/trezor-t2b1/` and
`-t3b1/`.

#### Firmware that installs its own bootloader

Found 2026-12-09, from the image's code (Safe 3 rev. B 2.13.1, loaded at
`0x0C050000`; the same strings and reader in every Safe 3, Safe 5 and
Model T firmware from 2.6; the decompression messages from 2.9.0)
and black-box. A firmware carries the bootloader it names. At its first
start (in a syscall from the app, `0x0C055E50`) it compares the carried
one with the one in flash and, when they differ:

1. decompresses the carried header and checks it ("Bootloader header
   decompression failed", "Invalid embedded bootloader"), its signature
   ("Invalid embedded bootloader signature") and the hash of its contents
   ("Invalid bootloader contents"), and the installed one's header
   ("Invalid bootloader header", "Incompatible bootloader found");
2. refuses a downgrade: a lower byte at +29 of the header than the
   installed one's ("Bootloader downgrade rejected"; 2 in every Safe 3 rev.
   B bootloader published, 2 in rev. A's 2.1.4 and 3 in its 2.1.16 and
   2.1.18). An older bootloader with the same byte is installed;
3. checks the board's model against the one the carried bootloader is for
   ("Incompatible embedded bootloader");
4. erases the bootloader's area and writes it, then goes on.

The model in step 3 is the **boardloader's board-capabilities block**
(`0x0C055638`): `TRZC` in the last 256 bytes of the boardloader's area
(`0x0C00FF00` on the U5 boards, `0x0800BF00` on the F4 ones), then
entries of a tag byte, a length byte and the value up to tag 0; tag 2 (4
bytes) the model, tag 3 (4 bytes) the boardloader's version. With no
block the firmware takes the board for a Model T (it compares with `T2T1`).
Our boardloader stand-in left none, so a firmware that had a bootloader to
install stopped on "Incompatible embedded bootloader": the Safe 3's 2.13.1
on 2.1.16, the rev. A's 2.8.7–2.10.0 and the Safe 5's 2.10.0 on 2.1.16.
The stand-in now leaves one (`boot::capabilities`: the model's tag, and
version 1.0.0.0 for itself [?], which no firmware seen does more with than
keep a copy).

Past that the firmware starts the OPTIGA a second time, and resets the
part first by pulsing a GPIO low for 10 ms (PE13 on the rev. B, PD9 on the
rev. A, PB1 on the Safe 5; from the image's code, the part's reset or its
supply [?]). rsemu 0.0.29's OPTIGA has no such input, kept the link state
of the first session, answered the second `OpenApplication` with a bare
acknowledge, and the firmware stopped on "Cannot initialize optiga /
optiga_init.c:62"; a stop-gap gives it the reset (*Stop-gaps in wltemu*,
below; the issue for rsemu is in *rsemu work*). rsemu 0.0.30 gave the
model its `rst` and `vcc` pins (rsemu#221), but a board wire from the GPIO
did not reset the part (2026-12-10, below), so the stop-gap stays.

With both, checked 2026-12-09:

| board | firmware | on bootloader | result |
|---|---|---|---|
| Safe 3 rev. B | 2.13.1 | 2.1.16 at power-on, or installed through it | 2.1.18 in flash from about 0.5 s (`0x0C010010`), then the lock screen and `Features` 2.13.1 |
| Safe 3 rev. A | 2.13.1 | 2.1.16, the same two ways | sector 5 erased and 2.1.18 written in about 2 s (`0x08020010`), then `Features` 2.13.1 |
| Safe 3 rev. A | 2.8.7 – 2.10.0 | 2.1.4 (2.8.0's) | each runs (`Features`; the five scenarios, *Safe 3 rev. A, What runs*); 2.8.7 and 2.10.0 seen writing their 2.1.8 (`0x08020010`) |
| Safe 3 rev. B | 2.8.9 | 2.1.10 (2.8.10's) | writes its 2.1.8 (same byte at +29) and runs |
| Safe 3 rev. B | 2.8.7 | 2.1.10 | writes its 2.1.8 and runs (the five scenarios), since the stand-in leaves the clock at 160 MHz (below) |
| Safe 3 rev. B | 2.8.3 | 2.1.10 | writes its 2.1.8 (done by 0.45 s) and runs (the five scenarios), since the stand-in leaves the SRAM unprivileged (below) |
| Safe 5 | 2.8.9 – 2.10.0 | 2.1.16 (2.11.0's) | each runs (`Features`; the five scenarios, *Safe 5, What runs*); 2.8.9 and 2.10.0 seen writing their 2.1.10 (`0x0C010010`) |
| Safe 5 | 2.7.2 – 2.8.3 | 2.1.16 | never start their SysTick and wait on it (below) |
| Model T | 2.8.1 | 2.1.4 (2.7.2's) | runs (the five scenarios, *Model T scenarios*); 2.1.4 left in place after 15 s, where 2.8.7 on 2.1.4 writes its 2.1.8 (`0x08020010`) within 6 s. Not looked into |

So a release naming an unpublished bootloader runs as it does on a device
that was updated to it from an earlier release: on that release's
bootloader, replaced at the first start by the one it carries. `bootloader
auto` does exactly that for every unpublished bootloader a manifest names
(docs/firmware.md, *Model T, Safe 5 and Safe 3 rev. B bootloaders*): the
nearest earlier release's bootloader (Safe 3 rev. A: 2.8.0's 2.1.4; Model
T 2.8.1: 2.7.2's 2.1.4), or with none, the nearest later one's (Model
T 2.0.5 – 2.0.9, which name 2.0.0 and carry no bootloader: 2.0.10's
2.0.2, kept). The Safe 5's 2.1.6 – 2.1.10 and the rev. B's 2.1.8 (until
2026-12-10 and 2026-12-11, taken from 2.11.0's 2.1.16 and 2.8.10's
2.1.10) are made by wltemu instead (*`bootloader auto` produces them*,
below).

**Safe 5 2.7.2 – 2.8.3 on 2.1.16: SysTick.** From the image's code
(2026-12-09): bootloader 2.1.16 writes 0 to `SYST_CSR` before it starts the
firmware (`0x0C01D40A`), and these releases never start SysTick again
before they first wait on it: 2.7.2 (and 2.8.0, the same blank screen) in
`HAL_Delay`-like code (`0x0C082F98`: `WFI` until the tick counter at
`0x30009AFC`, which only the SysTick handler increments, has moved on),
called for the 10 ms low pulse on PB1 at `0x0C0AD1E4`; 2.8.1 (and 2.8.3,
the same lock screen) in a microsecond delay built from the tick and
SysTick's current value (`0x0C0A0712`). Both leave the screen as it is,
USB never enumerates. The firmware seems to count on the bootloader
leaving SysTick running, as the 2.1.6 – 2.1.9 these releases name
presumably did [?]; 2.8.7 and later start it themselves. So these
releases are not runnable without the bootloader they name, which is
not published; this is the stock pair's behaviour, not the emulator's.
A device on 2.1.16 refuses 2.7.2 – 2.8.1 outright and takes 2.8.3 only to
stop on it (settled 2026-12-10, *2.7.2 – 2.8.1 and bootloader 2.1.6*,
below).

**Trying them on a bootloader a later release installs** (2026-12-10,
rsemu 0.0.30, black-box). A release that installs its own bootloader
leaves it in flash, so the emulator itself produces the unpublished
bootloaders: 2.8.9 on 2.1.16 writes its 2.1.10 to `0x0C010000` by 750 ms
(`TRZB`, `T3T1`, 2.1.10, 0x400 + 0x1E000 bytes), 2.8.7 its 2.1.9. A
device downgraded from 2.8.9 to 2.8.3 sits on exactly that 2.1.10. Read
out of the emulated flash (never kept in the repository), and put back as
the bootloader:

- **2.1.10 needs more of the boardloader** than 2.1.16 does. It sets up
  no clock (as the Safe 3's 2.1.10), never clocks GPIOD nor configures the
  FSMC's pins (`RCC_AHB2ENR1` = `0x00060032`, `GPIOD_MODER` = 0 at 1 s),
  and then waits for good on a black screen, polling the panel's TE. With
  the stand-in leaving the Safe 3's clock (`t3::CLOCK_T3B1`), the SRAM
  unprivileged, the FSMC's pins and the panel awake with TE on
  (`t3::HANDOFF_T3T1`, the values bootloader 2.1.16 leaves), 2.1.10 starts
  the firmware: **2.8.9 on its own 2.1.10** reaches its lock screen and
  enumerates at 4 s, as a Safe 5 does at every power-on after its first
  start. Firmware on 2.1.16 is unaffected (2.1.16 programs all of it
  over the stand-in's values).
- **2.8.3 on 2.1.10** then writes its 2.1.8 (`0x0C010010` = 2.1.8 by
  1 s) and, at 909 ms, stops on a MemManage fault (`CFSR` = `0x82`,
  `MMFAR` = `0x10`): a NULL-based read of 16 bytes, in code that allocates
  from the heap in SRAM3 just after the OPTIGA's `OpenApplication` (which
  succeeds). The screen shows only fragments. **2.7.2** stops the same way
  (`MMFAR` = `0x10`) without installing its 2.1.6.
  **Found and fixed on 2026-12-10** (rsemu 0.0.31): the stand-in's fault.
  `WLTEMU_EXC` showed the firmware dropping to unprivileged thread mode
  (`CONTROL` = 1) just before the fault, with its heap pointers at
  `0x3007E5D0` and `0x30080000`, in SRAM3. SRAM3 is 512 KiB, 32
  super-blocks of MPCBB3 (RM0456 Rev 7 §5.4, Table 33; rsemu's `st.gtzc`
  has the same 32), and `t3::sram_unprivileged` cleared only the first 16
  `PRIVCFGR` words, so the upper 256 KiB stayed privileged and every
  unprivileged access there read zero (the silent fail of §5.4.2): a NULL
  from the allocator. With all 32 cleared, **2.7.2, 2.8.0, 2.8.1 and 2.8.3
  on that 2.1.10 reach their lock screens and enumerate**
  (`1209:53c1` configured within 8 s). Releases on 2.1.16, and the
  Safe 3 rev. B's 2.8.3 on its 2.1.10, are unaffected (checked).
  Their screen still showed only fragments (the lock screen's rings, a
  few vertical strokes, no text) and the UI never moved on to
  `ResetDevice`'s screens. **Also the stand-in:** these releases and
  that 2.1.10 never program GTZC1's TZSC (`SECCFGR1`–`3`, `PRIVCFGR1`–`3`
  all read zero, where 2.1.16 and firmware 2.8.7 – 2.13.1 leave
  `SECCFGR` = `0x000FFFFF` / `0x000001FF` / `0x007FFFFF`), and they draw
  through the DMA2D (two million DMA2D register reads in 2 s): with
  `SECCFGR3.DMA2DSEC` clear the DMA2D is a Non-secure master (RM0456 Rev
  7 §5.4, Table 4), so its writes into the Secure frame buffer were
  dropped. The stand-in now leaves the DMA2D a Secure master
  (`SECCFGR3.DMA2DSEC`, `t3::TZSC_SECURE`, the Safe 5 only) [?], and
  2.7.2 – 2.8.3 draw their UI and run the scenarios (below). Only that
  bit: what else the boardloader leaves in the TZSC is in *The TZSC the
  boardloader leaves*, below.
- **2.1.9** (from 2.8.7) did not start any firmware on the stand-in: it
  polled RCC and three GPIO ports every 100 µs for good. **Found
  2026-12-10** (from the image's code and black-box): that is its
  `HAL_Delay`-like wait (`0x0C019180`), which reads a tick count at
  `0x30000680` that only its SysTick handler (`0x0C01CE2C`) increments,
  and `WLTEMU_EXC` showed SysTick off (`syst=0x0/0`). 2.1.9 never programs
  SysTick (no SysTick register in its image; 2.1.10 and 2.1.16 program it,
  2.1.10 to a reload of 159 999), and its reset handler ends with `cpsie
  f`, as every Trezor stage's does. So the boardloader leaves SysTick
  running [?], as on the Model T (bootloaders 2.0.2 and 2.0.3), and enters
  the bootloader with `FAULTMASK` set. The stand-in now does both on the
  Safe 5 (`t3::SYSTICK_T3T1`: 1 ms of the 160 MHz core, reload 159 999,
  `CSR` = 7, the last step; `direct::image_masked` on both U5 boards), and
  2.1.9 starts 2.8.7 (and 2.8.3), which enumerate. The other bootloaders
  are unaffected: 2.1.10 and 2.1.16 program SysTick over it, 2.1.16 stops
  it before its jump.

**`bootloader auto` produces them** (2026-12-10). A firmware that
installs its own bootloader leaves it in flash, so the emulator itself
can make the unpublished ones: `t3::installed_bootloader` runs the
release on a bootloader, waits until another bootloader is in flash, and
reads it back twice, 200 ms apart (`TRZB` header, the model's tag, the
header's lengths at +4 and +12). `sources::TREZOR_DERIVED_BOOTLOADERS`
names how each is made, and `bootloader auto` (the CLI, `wltemu matrix`,
`wltemu serve`) takes them as if published, running the install once and
keeping the result in the firmware cache (`files/trezor/derived/`, with
its first-seen SHA-256 beside it; never in the repository):

| bootloader | installed by | over | bytes | then runs |
|---|---|---|---|---|
| 2.1.6 | carried by 2.7.2 (the same in 2.8.0 and 2.8.1), inflated | | 109 568 | 2.7.2 – 2.8.1 |
| 2.1.9 | 2.8.7 | 2.1.16 (published) | 115 712 | 2.8.7 |
| 2.1.8 | 2.8.3 | that 2.1.9 | 115 712 | 2.8.3 |
| 2.1.10 | 2.8.9 | 2.1.16 | 123 904 | 2.8.9 – 2.10.0 |
| Safe 3 rev. B 2.1.8 | carried by 2.8.3 (the same in 2.8.7 and 2.8.9), inflated | | 96 768 | 2.8.3 – 2.8.9 (since 2026-12-11) |

So every Safe 5 release runs on the bootloader it names, as on a device
updated to it (or, for 2.7.2 – 2.8.1, as one that never left them).
`wltemu fw installed-bootloader <model> <version> <bootloader file>
<out>` makes one by hand. **The browser build makes them too** (since
2026-12-10): `bootloader auto` answers the page `{derived: {file,
version, installer, on}}` for one of them, and the page fetches the
release (and the bootloader it goes over, made the same way first if it
is one of these), runs `wltemu_derive_bootloader` (`src/wasm.rs`: the
same `t3::derived_bootloader` the CLI calls) in a worker of its own, and
keeps the result in the browser's Cache Storage with its SHA-256
(`web/src/firmware/index.js`, `derivedBootloader`). The 2.1.9 the page
makes is the CLI's byte for byte (`web/e2e/run.mjs`, "Safe 5 2.8.7: the
bootloader Trezor does not publish, made in the page", which runs on
cached images and skips without them; 2.1.9 in about 3 s in headless
Chrome). Over `wltemu serve` the server makes them, as `wltemu fw` does
(`firmwareFetch` with the bootloader); a page on a server that fetches no
firmware, which fetches the files itself, has the server make it from
them (`deriveBootloader`, since 2026-12-11: the same
`t3::derived_bootloader_named` as `wltemu_derive_bootloader`;
`tests/serve.rs`). The page's copies of `TREZOR_DERIVED_BOOTLOADERS`
and `TREZOR_UNPUBLISHED_BOOTLOADERS` (`web/src/firmware/index.js`, which
it needs before any wasm is loaded) are checked against the library's by
`tests/trezor_web_lists.rs`.

**2.7.2 – 2.8.1 and bootloader 2.1.6** (settled 2026-12-10, from the
images and by running them). Until then these three ran on 2.8.3's 2.1.8,
taken for a device downgraded from 2.8.3, because none of them was seen
to install the 2.1.6 they name over 2.1.8 – 2.1.10. Why, and that no such
device can exist:

- **The carried bootloader.** A Safe 5 release keeps the bootloader it
  carries as a raw DEFLATE stream (RFC 1951) in its image, with the
  stream's address as a literal (2.7.2: the stream at `0x0C1D29C0`, the
  literal at `0x0C082EDC`; from the image's code). 2.8.3's inflates to
  the 2.1.8 it writes into flash, byte for byte; 2.7.2's, 2.8.0's and
  2.8.1's to one and the same 2.1.6 (`TRZB`, `T3T1`, 2.1.6, 109 568
  bytes).
- **Monotonic versions.** The byte at +29 of a bootloader's header is 1 in
  that 2.1.6 and 2 in 2.1.8, 2.1.9, 2.1.10 and 2.1.16; the same byte of a
  firmware's `TRZF` header is 1 in 2.7.2, 2.8.0 and 2.8.1 and 2 from 2.8.3
  on. A release does not install a bootloader whose byte is lower than the
  installed one's (*step 2* above): so 2.7.2 – 2.8.1 never install 2.1.6
  over 2.1.8 or later. (2.8.3 does install its 2.1.8 over 2.1.9: the same
  byte, an older version.)
- **The bootloaders refuse those releases.** Run, through bootloader mode
  and `trezor upload` (the `bootloader-update.wlt` steps): on 2.1.16 (with
  2.11.0 or 2.13.1 installed) 2.7.2 is refused at its first chunk,
  `Failure "Firmware downgrade protection"`; on 2.1.8 (with 2.8.3
  installed) `Failure "Cannot downgrade to this version"`. On 2.1.16, 2.8.3
  (byte 2) is accepted and written (`Success`) and then never starts (the
  SysTick 2.1.16 stops, above), while 2.8.9 and 2.10.0 are accepted and
  run. So **a device on 2.1.16 takes none of 2.7.2 – 2.8.3 in a usable
  way**: it refuses 2.7.2 – 2.8.1 and is left stuck by 2.8.3.

A device that runs 2.7.2 – 2.8.1 is therefore on the 2.1.6 they carry,
as it left the factory. `bootloader auto` now gives them that one
(`TREZOR_DERIVED_BOOTLOADERS`: inflated from 2.7.2's image by
`t3::carried_bootloader`, no run needed), and 2.7.2 on it reaches its lock
screen and enumerates at about 5 s, and passes `onboarding.wlt`.

**Bootloader 2.1.9 and an uploaded 2.8.3** (settled 2026-12-11,
black-box). A run of the `bootloader-update.wlt` steps on 2.8.7 / 2.1.9
with `trezor upload fw:2.8.3` sat on "Waiting for host..." after the
first piece and timed out waiting for `Success`. Not the emulation, and
not the tap's position: the scenario's timing. 2.1.9 takes the first
piece (16 384 bytes, the headers) and keeps "Waiting for host..." up for
about 0.7 s while it checks it, so `settle 500ms` returned before the
confirmation came up and the INSTALL tap landed on the old screen. The
confirmation is **"DOWNGRADE FW / Firmware version 2.8.3 by Trezor"**
(CANCEL / INSTALL; 2.8.9 instead gets "UPDATE FIRMWARE"), and once it is
up 2.1.9 lets taps pass for a while: INSTALL or CANCEL tapped 1 s or 2 s
after it changed nothing, 4 s after it was taken (2.1.16's screen takes a
tap 1 s after). Measured on rsemu 0.0.33 (2026-12-13; the screen's title
changes at 8.57 s and the confirmation is whole 50 ms later): a tap
(80 ms) 1.5, 2.0, 2.1, 2.2 or 2.3 s after is ignored, 2.4 s and later is
taken; a press held from 1.0 to 2.0 s is ignored, one held from 1.0 to
2.6 s is taken. Through those 2.3 s the bootloader reads the touch
controller **not at all** (no I2C1 transfer: the MMIO counts of runs
stopped at 8.57 s and at 10.87 s differ only in the FMC, the TE pin PD12
it polls, EXTI and SRAM), so it is a pause before 2.1.9 starts taking
input on that screen, not a touch the emulation loses: a finger still
down when it ends counts [?: what the pause is for, e.g. a backlight
fade, is not established]. Awaited as a change of screen and tapped 4 s
later, **2.1.9 accepts 2.8.3**: it asks for the
other twelve pieces, writes them ("Installing firmware"), answers
`Success` and restarts into 2.8.3, which answers `Features` 2.8.3 and
writes its 2.1.8 over 2.1.9 (`0x0C010010` = 2.1.8 by 56 s): the same
byte at +29, an older version, as above. `bootloader-downgrade.wlt`
(`scenarios/trezor-t3t1/`) runs it.

**Bootloader 2.1.9 and an uploaded 2.8.9, to the end** (rsemu 0.0.33,
2026-12-13): the same steps with `trezor upload fw:2.8.9` get **"UPDATE
FIRMWARE / Firmware version 2.8.9 by Trezor"**; INSTALL tapped 3.5 s
after it, 2.1.9 takes all thirteen pieces (1 553 408 bytes), answers
`Success` at 40 s, restarts, and 2.8.9 answers `Features` 2.8.9 at 60 s
and shows its lock screen. And 2.8.9 replaces 2.1.9 with its own
bootloader as it replaces 2.1.16 (`a_safe_5_release_installs_its_bootloader`
with `WLTEMU_T3T1_BOOTLOADER` the 2.1.9 `bootloader auto` makes: passes).

**The TZSC the boardloader leaves** (2026-12-10, rsemu 0.0.32,
RM0456 Rev 7 §5 and black-box). GTZC1's TZSC resets every `SECCFGRx` and
`PRIVCFGRx` to 0 (§5.6.2, §5.6.5: every securable peripheral Non-secure
and unprivileged); TZEN = 1 makes only the MPCBBs reset Secure and
privileged (§5.4.6). `WLTEMU_PEEK` of `TZSC_CR`, `SECCFGR1`–`3` and
`PRIVCFGR1`–`3` once each stage runs:

| stage | `SECCFGR1`–`3` | `PRIVCFGR1`–`3` | `TZSC_CR.LCK` |
|---|---|---|---|
| bootloader 2.1.16 + firmware 2.13.1 | `000FFFFF` `000001FF` `007FFFFF` | the same | 0 |
| firmware 2.8.7 (on 2.1.9), 2.8.9 (on 2.1.10 or 2.1.16) | the same | the same but `PRIVCFGR3` = `007FFFDF` (the DMA2D unprivileged) | 0 |
| bootloaders 2.1.8 – 2.1.10, firmware 2.7.2 – 2.8.3 | never written: what the stage before left | the same | 0 |

So only the older stages see the boardloader's values, and what they show:

- **`PRIVCFGR1`–`3` clear.** With all three set as the later stages set
  them (tried, not kept), 2.7.2 and 2.8.3 on 2.1.8 never enumerate on USB:
  their thread mode runs unprivileged, and an unprivileged access to a
  privileged peripheral reads zero and is ignored (§5.4.2). On a device
  they enumerate, so the boardloader leaves them clear (their reset
  value).
- **`SECCFGR3.DMA2DSEC` set** (above): with it clear the DMA2D, a Non-secure
  master then, cannot write the Secure frame buffer.
- **The other `SECCFGR` bits: not observable from these stages.** A
  peripheral's bit only refuses Non-secure transactions (§5.4.2: a Secure
  access to a Non-secure peripheral passes); every stage runs Secure, and
  the bus masters they drive besides the core are the DMA2D and the
  GPDMA, whose channels carry their own security (§17.4.14). With all
  three words as 2.1.16 sets them (tried, not kept), 2.7.2, 2.8.1 and
  2.8.3 boot and enumerate as before and 2.8.3 passes `restore.wlt`.
  Round 3's "2.8.9 on 2.1.16 lost the word-count tap" with them was not
  the TZSC: with the DMA2D bit alone, seeds 2 – 4 of the same build lost
  it too. `WLTEMU_TOUCH_I2C=1` showed why: the scenario tapped "Tap to
  continue" while the lock screen still held still before the terms came
  up, the firmware read only that tap's lift-up, and every later tap
  landed a screen early. The Safe 5's `recover-abandon.inc` and
  `onboarding.wlt` now take the device's `ButtonRequest` (the terms are up)
  before they tap.

The stand-in keeps the one bit the evidence needs (`t3::TZSC_SECURE`); the
rest is the reset value, which no stage seen can tell from the later
stages' values [?].

**Safe 3 rev. B 2.8.3 and 2.8.7 on 2.1.10: the clock.** (2026-12-09, from
the image's code and black-box.) They stopped on "Cannot initialize
optiga." after about 23 s of virtual time. `WLTEMU_PEEK` of `RCC_CR` and
`RCC_CFGR1` showed the whole boot on the 4 MHz MSIS the part resets to
(`CR` = `0x35`, `CFGR1` = 0): bootloader 2.1.10 sets up no clock (its own
start took 4.8 s), and neither do 2.8.3 and 2.8.7, where 2.8.9 does
(its clock set-up ends at `0x0C0613F4`: PLL1 from HSI16 to 160 MHz, four
wait states, `SystemCoreClock` = 160 000 000) and bootloaders 2.1.16 and
2.1.18 leave the same registers. 2.8.7 nevertheless starts with
`SystemCoreClock` = 160 000 000 in its initialised data (`0x0C07EA2C`),
so it counts on an earlier stage having set the PLL: the boardloader
[?]. At 4 MHz its interrupt-driven I2C (I2C1 handled at IRQ 55/56)
lost the race with its own timeout: the OPTIGA tap (`WLTEMU_OPTIGA=1`)
showed the `OpenApplication` frame cut after 14 of its 27 bytes, ten
times, then the error. The boardloader stand-in now leaves the clock as
2.8.9 sets it (`t3::CLOCK_T3B1`): 2.1.10 starts the firmware in 0.15 s,
2.8.7 writes its 2.1.8, enumerates at 3.5 s and passes all five scenarios
(`wltemu matrix`, rsemu 0.0.29, 5 of 5), and the releases that set the
clock themselves did not move (2.8.9, 2.8.10, 2.10.0, 2.13.1: 20 of 20,
an empty prefix cache, `--jobs 2`). No second boot or power cycle is
involved.

**Safe 3 rev. B 2.8.3 on 2.1.10: the SRAM's privilege.** (2026-12-09,
from the image's code and black-box.) With the clock fixed, 2.8.3 wrote
its 2.1.8 (done by 0.45 s), opened the OPTIGA's application and, about
40 ms later (492.5 ms of virtual time, seeds 1 to 4 alike), stopped on
"INTERNAL ERROR (UF)": a UsageFault with `CFSR.INVSTATE`. Sampling every
2 µs never caught the stacked frame, because there was none to catch.
`WLTEMU_STEP=<µs>` (below) single-steps the core and prints the last 64
instructions before a fault status bit rises; from 492 515 µs it shows:

- `0x0C0A0E40` (called from `0x0C0826C2`, after the OPTIGA start-up):
  `MOVS r3, #1; MSR CONTROL, r3; ISB`: thread mode drops to unprivileged;
- the next function (`0x0C080810`, a stack-protected one) pushes
  `{r0, r1, r2, lr}` and loads the stack canary from `0x30001E90`: the
  load returns 0 and none of the pushed words reaches the stack (a debug
  read still shows the old contents), and the `LDR PC, [SP], #4` at
  `0x0C08084C` loads 0 into the PC, Thumb bit clear: the INVSTATE fault.
  Its exception frame is lost the same way, so the handler finds garbage.

So every unprivileged data access to SRAM1 and SRAM2 read zero and was
ignored. That is the GTZC behaving as RM0456 Rev 7 says: with TZEN = 1
every `MPCBBz_SECCFGRx` and `PRIVCFGRx` resets to `0xFFFFFFFF`, "making
these internal memories block secure and privileged by default" (§5.4.6),
and an unprivileged access to a privileged block "follows a silent-fail
behavior, returning all zero data for read and ignoring any write", no
bus error (§5.4.2). rsemu's `st.gtzc` models both. Neither 2.8.3 nor the
2.1.8 it carries nor bootloader 2.1.10 holds a GTZC address anywhere in
its image; 2.8.7, 2.8.9 and bootloader 2.1.16 do and program the MPCBBs
themselves (`WLTEMU_PEEK` of `PRIVCFGR`: all of SRAM1–3 unprivileged but
SRAM1's last block and the start of SRAM2; 2.8.7 at about 560 ms, 2.1.16
at about 200 ms). So on a device the stage before 2.8.3, the boardloader,
must leave the SRAM unprivileged [?]. The stand-in now does
(`t3::sram_unprivileged`: every `PRIVCFGR` of MPCBB1–3 cleared, the
blocks still Secure), and 2.8.3 writes its 2.1.8, reaches its lock
screen, enumerates at about 3.2 s and passes all five scenarios (below).
The releases that program the GTZC themselves did not move (2.8.7,
2.8.10, 2.13.1: 15 of 15, `--jobs 3`, an empty prefix cache). Not an
emulation fault: no rsemu issue.

On bootloader 2.1.16 or 2.1.18 instead 2.8.3 waits forever in a
`HAL_Delay`-like `WFI` loop at `0x0C082544` on a tick SysTick never moves
(both stop SysTick before the jump, as the Safe 5 2.7.2 – 2.8.3 case
above); `bootloader auto` does not use them for it.

**Safe 3 rev. B 2.8.3 – 2.8.9 on their own 2.1.8** (2026-12-11, from the
images and black-box). Until then they ran on 2.8.10's 2.1.10, as on a
device downgraded from 2.8.10, and wrote their 2.1.8 over it at the first
start. A device that left the factory with one of them never saw 2.1.10:
2.8.3 is the rev. B's first release (the manifest's `min_firmware_version`
for every later one), and all three releases carry **one and the same
2.1.8** (inflated by `t3::carried_bootloader`: SHA-256 `7d18d81e…`,
96 768 bytes, monotonic byte 2), which 2.8.3 writes over 2.1.10 byte for
byte (`wltemu fw installed-bootloader`). The method is sound: 2.8.10's
carried 2.1.10 is the published `bootloader-t3b1-2.1.10.bin` byte for
byte. Whatever the factory wrote first (the manifests' `min_bootloader_version`
is 2.1.7, never published [?]), a unit running 2.8.3 – 2.8.9 is on that
2.1.8 from its first start on. So `bootloader auto` now inflates it from
2.8.3 (`TREZOR_DERIVED_BOOTLOADERS`) and they boot on it directly.

On it they first sat on the bootloader's boot screen (the padlock and
"Trezor Safe 3") with USB down: `WLTEMU_EXC` showed the core in 2.1.8
(`VTOR` = `0x0C010400`) at `0x0C0191B0`, re-reading a word at
`0x3000066C`, SysTick off (`syst=0x0/0`): the same wait the Safe 5's
2.1.9 makes on a tick only its SysTick handler moves. The rev. B's
stand-in now leaves SysTick running too (`t3::SYSTICK`, as on the Safe 5,
last in the hand-off); 2.1.8 starts 2.8.3, which enumerates by 5.5 s.
Bootloaders 2.1.10, 2.1.16 and 2.1.18 program SysTick (or stop it)
themselves, over it.

**"INTERNAL ERROR / SO @ 0x0C06AA74"** (Safe 3 rev. B, 2.13.1 installed
through 2.1.16, `bootloader-update.wlt` with seeds 1 and 7 of 1–7): a
stack-limit UsageFault (`CFSR.STKOF`) at the `SUB SP, #204` of the
function at `0x0C06AA70`. It is the firmware's own stack running out, not
an emulation fault. From the image's code and black-box:

- the update in step 1–4 runs in the SVCall handler (priority 0xF0), on
  the 8 KiB kernel stack (`0x30030000`–`0x30032000`, `MSPLIM` =
  `0x30030080`, set by the reset handler); its frame is 3472 bytes, and the
  ed25519 check of the carried signature (`0x0C06DEF0`) goes below
  `0x30030300`;
- SysTick (priority 0x80) preempts it; its timer dispatch (`0x0C066D18`)
  runs a random-delay callback (`0x0C059274`) that takes a byte from a
  64-byte pool and, when the pool is spent, refills it with a ChaCha DRBG
  (`0x0C06B6DC`, whose block function is `0x0C06AA70`): 496 bytes more,
  the 8-word exception frame included (`EXC_RETURN` `0xFFFFFFF1`, no FP
  context);
- the fault needs that refill to land while the verification is at its
  deepest (it preempted at `SP` = `0x30030298`). In a run where it
  preempted at `0x30030350` instead, the stack bottomed out at `0x30030118`,
  inside the limit.

The exception frame, the stack-limit check and the priorities (read back:
SVCall 0xF0, SysTick 0x80, `PRIGROUP` 3) are as the firmware programs and
RM0456/ARMv8-M define them, so whether a device hits it depends on its
timing alone, which the emulator does not reproduce cycle for cycle. On
the device a replug would start the update again. The T3B1 scenario uses
seed 2.

### Not working yet

- Direct boot of 2.6+: "Invalid bootloader header" (the firmware checks
  the bootloader; direct boot has none). With a bootloader these boot.
- No backlight model; the FT6x06's reset line and PC5's function are unknown.
- After a software reset (`RebootToBootloader`, or the bootloader starting
  a freshly installed firmware) the USB stays as the code before the reset
  left it until the next stage re-initializes it: rsemu 0.0.29 resets the
  core alone on `SYSRESETREQ`, the peripherals keep their state, where the
  part resets them all (RM0090 §6.1.2). So the host still sees the
  firmware's device (`1209:53c1`, configured) while the bootloader sits on
  its menu with its USB off; on the device it would see none. A message
  sent then is lost. Nothing depends on it (the bootloader's own USB
  initialization re-enumerates, *Bootloader mode*). rsemu#210 is fixed in
  0.0.30 (58586d1a: `SYSRESETREQ` resets the whole F4 or U5 part).
  `bootloader-update.wlt` still passes on the Model T, the Safe 5, the
  Safe 3 rev. B and the Model One on it (2026-12-10); the Safe 3 rev. A's
  needs the OPTIGA stop-gap (*Stop-gaps in wltemu*). Not re-checked: what
  the host sees on the menu now.

### Stop-gaps in wltemu

None since rsemu 0.0.25. The OTP area (programmable), the device signature,
USB OTG HS (bus `usbhs`) and DMA2D are the `stm32f427` machine's (#101,
#102); TE is the ST7789's own output, given its 10 MHz oscillator by an
edit in `t2.rs` (#99); and an edge on the touch /INT reaches EXTI4 through
`gpioc.in4` (#116). The `wltemu.*` stop-gap classes are gone.

## Safe 5 (T3T1) and Safe 3 rev. B (T3B1)

`machines/trezor-t3t1.board`, `machines/trezor-t3b1.board`,
`src/wallet/trezor/t3.rs`, `tests/trezor_t3.rs`. Status in the catalog:
**Runs** (both): on their stock bootloaders they reach their lock screens,
enumerate on USB and speak the wire protocol (below). Learned from firmware
2.13.1 (both), bootloaders 2.1.16 (Safe 5) and 2.1.16/2.1.18 (Safe 3), on
2026-12-06.

### Boot

Both models run every stage **Secure** on rsemu's `stm32u585-tz` (TZEN = 1):
the vector tables point into the flash's Secure alias and their initial SP
into Secure SRAM (`0x30032000` for the firmware).

- **Firmware** at `0x0C050000` (vendor header 0x400 bytes on the Safe 5,
  0x200 on the Safe 3, vector table after the 1024-byte `TRZF` header:
  `0x0C050800` / `0x0C050600`), contiguous. 1416 pointers land on string
  starts at that base in Safe 5 2.13.1, at most 143 at any other
  (docs/firmware.md).
- **Bootloader** at `0x0C010000` (`TRZB` header 0x400, model tag `T3T1` /
  `T3B1` at +24, vectors at `0x0C010400`): 125 (Safe 3 2.1.18) and 174 (Safe
  5 2.1.16) pointers land on string starts with that base, at most 6 with
  any other tried (0x0C00F000 – 0x0C020000).
- **Secret area**: the first two 8 KiB sectors, `0x0C000000`–`0x0C003FFF`,
  left **erased**, as a factory leaves them (below).
- **Boardloader**: not published. Our direct-boot stub (`direct.rs`) sits
  right after the secret area, at `0x0C004000`, and the core resets there
  (SECBOOTADD0, an edit of the MCU file's `boot`). Its hand-off table is
  short: the RNG running, the FPU on, the clock at 160 MHz and the SRAM
  unprivileged (*Firmware that installs its own bootloader*), and on the
  Safe 3 the OLED up (below), on the Safe 5 the FSMC's pins and the panel
  awake with TE on (since 2026-12-10: bootloader 2.1.10, which 2.8.9 –
  2.10.0 install, needs all of it; 2.1.16 and the firmware it starts set
  the same values themselves, so their screens did not change). In the last 256 bytes before the bootloader
  (`0x0C00FF00`) it leaves the board-capabilities block the firmware reads
  the model from (*Firmware that installs its own bootloader*, above).

`WLTEMU_BOOTLOADER=<file>` (or `bootloader auto` in a scenario) runs a stock
bootloader behind the stub, as on the Model T; without one the stub enters
the firmware (direct boot, which stops on the firmware's "Invalid bootloader
header" screen: as on the Model T from 2.6, the firmware checks the
bootloader).

#### The secret area, and "version_check.c:29"

The bootloader stopped on **"Internal error / version_check.c:29"** while
our stub sat at the start of flash. Found black-box (the bootloader 2.1.16
image read as data and disassembled around the one place that names
`version_check.c`; no source):

- The bootloader carries a table of flash areas, each a list of (first 8 KiB
  sector, count): (0, 2) is the one its monotonic counters live in, (8, 16)
  the bootloader, (24, 8) and (32, 8) the two storage areas, (40, 208) the
  firmware, (248, 8) the area after it [?].
- A monotonic counter is a run of 16-byte blocks: its value is the number of
  blocks written before the first erased one, and any written block after
  that is an error. The bootloader's counter is at +0x30 of the area, the
  firmware's at +0x430, 0x400 bytes each.
- `version_check.c:29` is the bootloader setting its own counter (to 2 for
  2.1.16) and failing to read it back: our stub's code and its table at
  +0x100 made a written block after an erased one.
- The same area holds a `TRZS` header at +0 and, at +0x10, 32 bytes the
  bootloader copies into TAMP's backup registers (`0x56007D00`: SAES's boot
  hardware key) when the header is there ("Failed regenerating BHK", "secret
  erase failed" are its messages). Erased, the bootloader goes on without;
  the firmware then keeps its storage keys through the OPTIGA (below).

So the stub moved out of the area; nothing is minted into it (the device
starts as a factory-fresh one, and what the boot chain writes there, it
writes itself).

### What runs (rsemu 0.0.28, 2026-12-07)

| model | bootloader | firmware | screen | USB |
|---|---|---|---|---|
| Safe 5 | 2.1.16 | 2.13.1 | its lock screen (green rings, padlock), then the onboarding | 1209:53c1, the wire protocol: `Initialize` → `Features` (model "Safe 5", internal_model T3T1) |
| Safe 3 | 2.1.18 | 2.13.1 | "Trezor Safe 3" lock screen, then the onboarding | the same (model "Safe 3", internal_model T3B1) |

#### Scenarios

`scenarios/trezor-t3t1/`, `scenarios/trezor-t3b1/` (READMEs there): the
Model T's five, native, each on its stock bootloader (`bootloader auto`).
`wltemu matrix --versions all --jobs 4`, rsemu 0.0.28, 2026-12-07, every
release in the manifest, the prefix cache on (host time per run; the host
was shared with other work):

| model | firmware | bootloader | onboarding | restore | passphrase | sign-message | sign-btc |
|---|---|---|---|---|---|---|---|
| Safe 5 | 2.11.0 – 2.13.1 (10 releases) | 2.1.16 | **pass** (up to 3.5 min) | **pass** (about 4 min) | **pass** | **pass** | **pass** |
| Safe 5 | 2.8.9 – 2.10.0 but 2.9.0 (5) | 2.1.16 (2.11.0's; 2.1.10 is not published), replaced by its own 2.1.10 | **pass** (2–2.5 min) | **pass** (2.5–3 min) | **pass** | **pass** | **pass** |
| Safe 5 | 2.9.0 | the same | stops on first boot, as the Safe 3's (below) | | | | |
| Safe 5 | 2.8.7 | 2.1.16 (2.1.9 is not published) | **pass** (the older UI: "Swipe up") | **pass** | **pass** | **pass** | **pass** |
| Safe 5 | 2.7.2 – 2.8.3 (4) | 2.1.16 (`bootloader auto`; 2.1.6, 2.1.8 are not published) | wait on a SysTick the bootloader stopped (*Firmware that installs its own bootloader*) | | | | |
| Safe 5 | 2.7.2 – 2.8.3 (4) | the 2.1.10 2.8.9 installs, read out of the emulated flash and supplied (rsemu 0.0.31, since 2026-12-10) | **pass** | **pass** | **pass** | **pass** | **pass** |
| Safe 5 | 2.7.2 – 2.10.0 but 2.9.0 (8) | `bootloader auto`: the one each names, made in the emulator (2.1.8 for 2.7.2 – 2.8.3, 2.1.9 for 2.8.7, 2.1.10 for 2.8.9 – 2.10.0; rsemu 0.0.32, since 2026-12-10, later) | **pass** | **pass** | **pass** | **pass** | **pass** |
| Safe 3 | 2.11.0 – 2.13.1 (10) | 2.1.16, 2.1.18 | **pass** (1–2 min) | **pass** (6.5–9.5 min) | **pass** | **pass** | **pass** |
| Safe 3 | 2.8.10, 2.9.1, 2.9.4, 2.10.0 | 2.1.10 | **pass** (1–1.5 min) | **pass** (6.5–8 min) | **pass** | **pass** | **pass** |
| Safe 3 | 2.9.0 | 2.1.10 | stops on first boot (below) | | | | |
| Safe 3 | 2.8.9 | 2.1.8, the one it carries (not published; `bootloader auto` inflates it from 2.8.3, since 2026-12-11; before, 2.8.10's 2.1.10, replaced by it) | **pass** | **pass** | **pass** | **pass** | **pass** |
| Safe 3 | 2.8.7 | the same | **pass** | **pass** | **pass** | **pass** | **pass** |
| Safe 3 | 2.8.3 | the same | **pass** | **pass** | **pass** | **pass** | **pass** |

**Re-run on rsemu 0.0.32** (2026-12-10, after the OPTIGA reset by its
pin landed): `wltemu matrix --versions all --jobs 3`, an empty prefix
cache, 3952 s of wall time: **100 of 105**, with no file supplied by
hand: every release on `bootloader auto` (2.7.2 – 2.10.0 on the
bootloader the emulator makes, *Firmware that installs its own
bootloader*), the stand-in leaving SysTick running and `FAULTMASK` set,
and the restore and onboarding tapping only after the device's
`ButtonRequest`. The five others are 2.9.0's first-boot crash. So every
release but 2.9.0 passes all five.

**Every release, 2.9.0 included** (2026-12-10, later; rsemu 0.0.32,
`--versions all --jobs 3`, an empty prefix cache for the new build, 4181 s
of wall time): **104 of 105** in one matrix run, with 2.7.2 – 2.8.1 on the
2.1.6 they carry (*2.7.2 – 2.8.1 and bootloader 2.1.6*) and 2.9.0
replugged once after its first-boot crash (`first-boot.inc`, *2.9.0's
first-boot crash*). The one failure was 2.9.0's onboarding reading `x`
in "express" in a face the font had not met; learned, the run passes. So
**105 of 105**: all five scenarios on all 21 releases.

**Re-run on rsemu 0.0.33** (2026-12-13; the crystal as `hse-hz`, the
GPDMA counter fix; `--versions all --jobs 3`, 4289 s of wall time):
**105 of 105** in one matrix run, every release on `bootloader auto`,
2.9.0 through `first-boot.inc`'s replug. The other models were not re-run as
matrices on 0.0.33; each passes `sign-message.wlt` on its latest release
(Model One 1.15.0, Model T, Safe 3 rev. A and rev. B 2.13.1, 2026-12-13),
and every Trezor board builds and boots its latest release.
**Re-run on the rsemu 0.2 crates** (2026-12-14, `--versions all --jobs
3`, 3858 s): **105 of 105**.

**The font relearned on rsemu 0.0.31** (2026-12-10). `trezor-t3t1.glyphs`
was learned again from scratch, screen by screen, from the emulator's own
renders (the Safe 3 and Model T fonts did not help: other typefaces), and
is now kept in the glyph repository's history (`~/.local/share/wltemu/
glyphs`, a local git repository, never published). On 2.13.1 all five
scenarios pass with it; then 2.10.0, 2.8.9 and 2.8.7 (each draws its own
variant of most glyphs: 2.8.9 and 2.8.7 a pixel apart, 2.10.0 asks
"Select word N of 12:" with a colon) were learned and pass too. The
recovery's "Word N of 12" is learned run by run, the words coming in
order (a script that reruns the restore and labels the title with the
next number).

`wltemu matrix --versions all --jobs 3` (rsemu 0.0.31, the prefix cache
on, 3576 s of wall time, 2026-12-10): **70 of 105**. The 35 others: the
five scenarios of 2.9.0 (its first-boot crash, below) and of 2.7.2 –
2.8.3 on `bootloader auto`'s 2.1.16 (they wait on SysTick), 25; and ten
glyphs the font had not met (the onboarding's words on 2.9.1, the check's
`v` on 2.11.0 – 2.12.4, two passphrase screens on 2.8.7 / 2.8.9). All ten
pass once learned and re-run. Then 2.7.2 – 2.8.3 on the emulator-made
2.1.10 (copies of the scenarios with `bootloader <file>`, after the two
stand-in fixes below): 14 of 20 in one matrix, the six others glyphs
(2.7.2 draws its word page lower, which `onboarding.wlt` now reads too),
all passing once learned. So **every release but 2.9.0 passes all five**:
75 runs on `bootloader auto`, 20 on the supplied 2.1.10. The early
releases' matrix ran the final build; the 70 and the ten re-runs ran
before the DMA2D hand-off (`t3::TZSC_SECURE`), which bootloader 2.1.16
overwrites (2.8.9's set and 2.9.1's onboarding re-run on the final build:
pass).

**On rsemu 0.0.30 (2026-12-10): the Safe 5's scenarios were not re-run.**
Its glyph font (`trezor-t3t1.glyphs`) is gone: it lived outside the
repository, as every font does (CLAUDE.md), and no copy of it was left.
The Safe 3's was down to a few dozen glyphs, and the rev. A's was missing
too. A TFT font has to be learned again screen by screen and release by
release (the text is anti-aliased, and 2.8.9 draws nearly every glyph a
pixel apart from 2.8.10). That was not done here.

What was checked on the Safe 5, with the stand-in's new hand-off
(*Firmware that installs its own bootloader*):

- `bootloader-update.wlt` passes, with a 1 s wait added before its
  INSTALL tap (the screen now settles about 0.5 s sooner);
- 2.13.1, 2.8.9 and 2.8.7 boot on `bootloader auto` and answer
  `Features`;
- 2.8.9 also runs on the 2.1.10 it installs.

The Safe 3 rev. B and rev. A fonts were rebuilt (*Safe 3 rev. A*, and
below).

**Safe 3 rev. B on rsemu 0.0.30** (2026-12-10). The font was first
rebuilt on 2.13.1: all five scenarios pass there, with the restore's
"WORD N OF 12" digits learned run by run (the words come in order). Then
`wltemu matrix --versions all --jobs 3` (the prefix cache on, 3704 s):
**64 of 90**. The 26 failures:

- the five on 2.9.0, its first-boot crash, as before;
- the onboarding on 2.8.3 – 2.9.1 (5 releases): word-face letters (`y`,
  `w`, `x`) the new font had not met;
- `sign-btc.wlt` on 2.8.3 – 2.13.0 (16 releases): the fee screen's "Fee
  rate:" and "sat/vB".

With those learned, all 21 failures that were not 2.9.0 were re-run and
passed (16 of 16 `sign-btc`, 5 of 5 onboarding; one boxed carousel `y`
learned along the way). So **85 of the 85 runnable runs pass**, every
release from 2.8.3 to 2.13.1 but 2.9.0. `bootloader-update.wlt` passes
too. Nothing pointed at the emulation.

**Re-run on rsemu 0.0.31** (2026-12-10, `--versions all --jobs 3`, the
prefix cache on, 2686 s of wall time, the final build with all 32 of
SRAM3's MPCBB words cleared by the stand-in): **85 of 90** in one matrix
run, every runnable run; the five others are 2.9.0's first-boot crash.
No glyph was missing.

**Every release, 2.9.0 included** (2026-12-10, rsemu 0.0.32, the
masked hand-over, `--versions all --jobs 3`, an empty prefix cache for the
new build, 2862 s): **90 of 90** in one matrix run, 2.9.0 replugged once
after its first-boot crash (`first-boot.inc`, *2.9.0's first-boot
crash*).

**2.8.3 – 2.8.9 on their own 2.1.8** (2026-12-11, rsemu 0.0.32, the
stand-in leaving SysTick running, `--versions all --jobs 3`, an empty
prefix cache for the new build, 2937 s): **90 of 90** in one matrix run,
2.8.3 – 2.8.9 booting straight on the 2.1.8 they carry (*Firmware that
installs its own bootloader*), every other release as before.

**Re-run on rsemu 0.0.33** (2026-12-13, its clock-tree change, `--versions
all --jobs 3`, the prefix cache on, 2905 s): **90 of 90** in one matrix
run. **Re-run on the rsemu 0.2 crates** (2026-12-14, `--versions all
--jobs 3`, 2820 s): 89 of 90 in the matrix run, the other one (2.12.2
`onboarding.wlt`) stopped by the host's disk filling up ("No space left on
device" saving a screenshot), and it passed when re-run alone: **90 of
90**.

Safe 5: 50 of the 50 runnable runs pass (1897 s of wall time); the
2.8.9 – 2.10.0 rows are of 2026-12-09 (rsemu 0.0.29, `--jobs 3`, the
prefix cache on: 25 of 25, 2.8.10 – 2.10.0 in 723 s of wall time), once
the font had learned what these releases draw differently (2.8.9 draws
nearly every glyph a pixel apart from 2.8.10's). A full run of all 21 releases then
(`--versions all --jobs 2`, the prefix cache on, 3752 s of wall time on a
shared host): 75 of 75 on the 15 runnable ones, the 30 others the six
releases above that stop. Safe 3: 74
of 75 (2275 s of wall time); 2.8.10's onboarding first failed on an `x` the font lacked (its
words included "express") and passes with it learned. The scenarios
passing from a prefix state took 1–2 min each. The Safe 3's 2.8.x rows
are of 2026-12-09 (rsemu 0.0.29; *Firmware that installs its own
bootloader*): 2.8.9 and 2.13.1, 10 of 10, `--jobs 2`, an empty prefix
cache, 372 s of wall time; 2.8.3, 5 of 5, `--jobs 3`, an empty prefix
cache, 222 s.

**2.9.0** (Safe 3 rev. B and Safe 5) stops at its first boot on a
MemManage fault: the release's own bug, and a replug gets past it
(*2.9.0's first-boot crash*, below).

Earlier, on rsemu 0.0.27 (2026-12-06, the Safe 5 on 2.11.1, 2.12.5,
2.13.1, the Safe 3 on 2.8.10, 2.10.0, 2.12.5, 2.13.1, with the stop-gaps
now gone), re-run with `checkpoint restored` at the end of each
`recover-abandon.inc` (docs/automation.md, *Prefix states*), `wltemu
matrix --jobs 4`: the same passes with no
prefix cache, with an empty one and with it filled (Safe 5, 15 of 15: 865
s, 391 s, 249 s of wall time; Safe 3, 20 of 20: 1443 s, 491 s, 106 s) (the
runs shared the host with other work, the no-cache ones with more of it,
so the ratios are rough).

What differs between releases: 2.12 shows page dots beside the Safe 3's
first word line and titles its check "SELECT WORD N OF 12:"; its total
screen confirms with both buttons ("CONFIRM" in the middle, the fee rate
on the right) where 2.13 holds the right one; the Safe 5's 2.11 asks
"Select word N of 12:" with a colon. The Safe 3's "CONFIRM" of a message
takes a hold, not a press.

Older releases:

- **Safe 5 before 2.11** name bootloaders 2.1.6–2.1.10, none published
  (404). On 2.1.16 instead, 2.8.10 and 2.10.0 stopped on "Internal error /
  Incompatible embedded bootloader": our stand-in left no
  board-capabilities block. With one (2026-12-09) they install the 2.1.10
  they carry over 2.1.16 (*Firmware that installs its own bootloader*),
  and `bootloader auto` runs them on 2.11.0's 2.1.16: all five scenarios
  pass on 2.8.9, 2.8.10, 2.9.1, 2.9.4 and 2.10.0. 2.9.0 stops on
  "INTERNAL ERROR / MM @ 0x0C05F924", the Safe 3 2.9.0's fault (from the
  image's code: the same flash-status poll through the Non-secure alias),
  taken as the release's own first-boot crash. 2.8.7 runs, on the older
  UI: its screens say "Swipe up" where 2.8.9 and later say "Tap to
  continue", and a tap there does nothing; the rest of what the scenarios
  touch (the word count, the keyboard and its suggestion, the word pages,
  the backup check, the circle tapped or held) is where 2.8.9 has it. The
  scenarios move on through `next.inc` (tap; swipe up if the screen still
  says "Swipe up"), and all five pass on 2.8.7 (2026-12-09, rsemu 0.0.29,
  `--jobs 3`, an empty prefix cache: 5 of 5, and 10 of 10 on 2.8.9 and
  2.13.1 with the same scenarios). The older UI's strings ("Swipe up",
  no "Tap to continue") are in every Safe 5 image before 2.8.9 (2.7.2 –
  2.8.7); 2.8.9 is the first with the newer one. 2.7.2 – 2.8.3 wait on a SysTick bootloader 2.1.16 stopped (*Firmware
  that installs its own bootloader*): not runnable on it; on the 2.1.10
  that 2.8.9 installs they run all five (since 2026-12-10). Since
  2026-12-10 (later) `bootloader auto` no longer borrows 2.1.16 for any
  of them: it makes 2.1.8, 2.1.9 and 2.1.10 itself, and each release runs
  on the bootloader it names (2.7.2 – 2.8.1 on 2.1.8).
- **Safe 3 2.8.10–2.10.0** run on their bootloader 2.1.10, which reads the
  RNG first thing without setting it up (it spins on `RNG_SR.DRDY` at
  `0x520C0804`): the boardloader must leave it clocked and enabled, and our
  stand-in does [?]. Past that, 2.1.10 verifies and starts the firmware,
  and the firmware never sets up the display either (below, *The display
  hand-off*). With both in the stand-in, all five scenarios pass on 2.8.10,
  2.9.1, 2.9.4 and 2.10.0 (2.9.0: its first-boot crash, above).
  2.8.3–2.8.9 name bootloader 2.1.8, not published, and carry it (one and
  the same in all three): `bootloader auto` inflates it from 2.8.3 and
  runs them on it (since 2026-12-11; before, on 2.8.10's 2.1.10, over
  which they installed it). 2.8.9, 2.8.7 and 2.8.3 run, 2.8.3 once the
  stand-in leaves the SRAM unprivileged, all three on 2.1.8 once it
  leaves SysTick running (*Firmware that installs its own bootloader*).

#### 2.9.0's first-boot crash

**Settled 2026-12-10: the release's own bug, not the emulator's.** Safe 3
rev. B and Safe 5 2.9.0 stop at their first boot on "INTERNAL ERROR / MM @
0x0C05F5E4" (Safe 5: `0x0C05F924`), a MemManage fault with `mmfar =
0x40022020`. From the image's code (Safe 3 rev. B 2.9.0, loaded at
`0x0C050000`) and black-box (`WLTEMU_STEP` up to the fault, with the
Secure MPU's eight regions read out of the core):

1. At its first boot the firmware finds OTP block 3 (`0x0BFA0060`, 32
   bytes) erased (`0x0C067EC0`: every byte `0xFF`), draws 32 random bytes
   and writes them there (`0x0C063178` → `0x0C067E10`), with the MPU in
   its OTP mode (mode 5 of the reconfiguration at `0x0C064208`: region 6
   the OTP and UID area, region 7 the peripherals through **both** aliases,
   `0x40000000`–`0x60FFFFFF`). The quad-word program is the Non-secure
   kind (`0x80000001`, as ST's HAL types an OTP write; the OTP sits in the
   Non-secure flash space, RM0456 Rev 7 §7.3.4), and the HAL-style program
   routine (`0x0C05F65C`) leaves that type in its state word
   (`0x30032018`) when it is done.
2. Later in the same boot the firmware erases a storage page with the MPU
   in its storage mode (mode 6: region 6 the storage area `0x0C030000`–
   `0x0C04FFFF`, region 7 the peripherals' **Secure** alias only,
   `0x50000000`–`0x60FFFFFF`). The erase routine (`0x0C05F83C`) first waits
   for the last operation (`0x0C05F5C0`), which picks the status register
   by the state word's top bit, still set from the OTP write:
   `FLASH_NSSR` through `0x40022020`, which no region of mode 6 covers and
   `PRIVDEFENA` is clear (`MPU_CTRL` = 3), so the read faults (ARMv8-M ARM
   DDI 0553, `MPUCheck`). The trace shows exactly that: `r4` = `0x40022020`
   picked at `0x0C05F5DC` from the state word `0x80000001`, the regions
   as above, `CONTROL` = 0 (privileged).
3. What changed: 2.9.0's default peripheral region (the literal at
   `0x0C0643B0`) starts at `0x50000000`; 2.8.10, 2.9.1 and 2.9.4 have
   `0x40000000` there (both aliases), so the same stale poll reads the
   Non-secure alias and passes. The Safe 5's 2.9.0 has the same change
   (`0x0C06421C`) against its 2.8.10 and 2.9.1. Safe 3 2.9.1's changelog
   reads "Fix crash on first boot".

Nothing in it depends on timing or on a peripheral model: the order of the
two flash operations, the MPU regions and the HAL's state are the
firmware's, and the MPU's behaviour is the architecture's. Earlier checks
(rsemu 0.0.30) ruled out the bootloader (the same fault on 2.1.10 and
2.1.16) and the flash's TrustZone watermarks (a factory part's,
`SECWM1R1` = `SECWM2R1` = `0x007F0000`). The Safe 3 rev. A's 2.9.0, on the
F4 (no TrustZone, no Non-secure alias), runs.

**On a device it is a first boot only.** The OTP write completed before
the fault (block 3 reads its 32 bytes afterwards, `WLTEMU_PEEK`), so at
the next power-on the block is written, the firmware skips step 1, and the
erase polls the Secure register. The Trezor boards now take a power cycle
(`Wallet::power_cycle`: rsemu's cold reset; the flash with its OTP area
and the OPTIGA keep their contents; the stand-in runs again): replugged
after the crash, 2.9.0 reaches its lock screen and enumerates (Safe 3 rev.
B on 2.1.10, 2026-12-10). The scenarios do what a person does: after the
first `run 3s` they include `first-boot.inc`, which power-cycles the
device when the screen is that crash screen (by its hash) and does nothing
otherwise. With it, Safe 3 rev. B 2.9.0 passes `onboarding.wlt` and
`sign-message.wlt` (rsemu 0.0.32, `--no-prefix-state`).

#### The display hand-off (Safe 3 rev. B, 2.8.10–2.10.0)

Found black-box on 2026-12-06 by comparing what 2.12.5/2.13.1 and 2.10.0
leave in the registers (`WLTEMU_PEEK`) and send to the panel (an SPI tap,
`WLTEMU_SPI=spi1`, which prints every burst on the bus's chip select 0):

- 2.10.0 writes SPI1 41 times and then reads it 3.4 million times in 8 s:
  SPI1 is not clocked (`RCC_APB2ENR` = 0), so its writes are lost and the
  status it polls never changes. It sets `PWR_SVMCR.IO2SV` itself, but
  never configures PG2/PG4 (SCK, MOSI), PG5, PG8 or PC8 (D/C): port G and
  PC8 stay at their reset values.
- 2.12.5 and 2.13.1 clock SPI1, configure those pins (PG2/PG4 on AF5,
  PG5/PG8 outputs driven high, PC8 an output), leave `SPI1_CFG1` =
  `0x30070007` and `CFG2` = `0x20420000`, and send the panel, before their
  first frame, 25 command bytes: `AE D5 80 A8 3F D3 00 40 8D 14 20 00 A1 C8
  DA 12 81 CF D9 F1 DB 40 A4 A6 AF` (display off; clock; multiplex 64;
  offset 0; start line 0; charge pump on; **horizontal addressing**;
  **segment remap and COM scan remapped**; COM pins; contrast; pre-charge;
  VCOMH; display on: SSD1306 rev 1.1 §9–§10). Each frame is then `00 10 40`
  and 8 × 128 bytes.
- 2.10.0 sends only `00 10 40` and the 1024 bytes. With SPI1 merely clocked
  the panel stays off; with display-on alone it draws in page mode, one
  page; with horizontal addressing too, the picture is turned 180°; with
  the remaps as well, it is right. So it relies on all 25 bytes having been
  sent before it.

The stand-in (`t3::HANDOFF_T3B1`, `t3::OLED_INIT`) leaves exactly that:
the clocks, the pins, SPI1's configuration, and the 25 bytes sent with D/C
low. That the real boardloader sends the same sequence is an inference
[?] (it is what the same vendor's later firmware sends), not an
observation. 2.12 and later redo it themselves.

Bring-up knobs used here (native builds): `WLTEMU_PEEK=<hex>,...` adds
the 32-bit words at those addresses to every diagnostics line (a debugger's
read: no side effects), and `WLTEMU_SPI=<bus>` prints every burst on that
transactional SPI bus's chip select 0 (`trezor/tap.rs`, `SpiLog`), both on
every Trezor board. `WLTEMU_STEP=<µs>` (`board::Board::step_trace`)
single-steps the core from that instant of virtual time and, when `CFSR`
or `HFSR` turns non-zero (or the PC reaches `WLTEMU_STEP_PC=<hex>`),
prints the last 64 instructions (PC, xPSR, SP, LR, r0–r3 and the four
words at SP, read as a debugger reads them) and exits: the instruction a
fault comes from, before its handler runs. `WLTEMU_EXC=1` adds SysTick,
PRIMASK, BASEPRI, CONTROL, r0–r7, the SVC/PendSV/SysTick priorities,
PRIGROUP, CCR and the NVIC enables to every diagnostics line. Not
timing-faithful: the rest of the machine runs only a nanosecond every 256
instructions or while the core sleeps, so start it just before the fault
(from a `WLTEMU_TRACE=1` run).

**No THP**: 2.13.1 on both answers a plain `Initialize` (wire id 0, `?##`
framing on 64-byte reports) with `Features`, as the Model T does; nothing
in the exchange asks for a Trezor Host Protocol handshake. Whether later
releases need one is not established here. The Safe 7 does: every
release answers a plain `Initialize` with `Failure` `InvalidProtocol`
(*Safe 7: round 10*).

**The OPTIGA, as the firmware provisions it.** On first boot 2.13.1 talks
to the part in the clear (no Shielded Connection, so the Platform Binding
Secret in `0xE140` is not used): it reads and rewrites the metadata of
`0xF1D0`, `0xF1D4`, `0xF1D8` (AUTOREF / PRESSEC objects, `Auto` access
conditions), the counters `0xE120`–`0xE122`, the key `0xE0F3` and the
symmetric key `0xE200`, writes a 32-byte secret to `0xF1D0` and then
authorizes against it (`GetRandom` into a session, `DecryptSym` in HMAC-SHA256
mode). The rsemu model mints a factory-fresh part from the machine seed;
nothing has to be paired in advance. rsemu 0.0.27 MACed the authorization's
challenge twice (rsemu#155), so the firmware stopped on **"derive_kek_set
failed / storage.c:861"** until a tap in front of the part fixed the
command up; 0.0.28 MACs it once and the tap (`src/wallet/trezor/tap.rs`)
is a trace only: `WLTEMU_OPTIGA=1` prints every I2C frame to and from the
part.

**Colours.** The Safe 5's panel is IPS glass, normally black [?], so the
`INVON` the firmware sends gives true colours on the device; the ST7789
model of 0.0.27 complemented them (the red error screen showed cyan).
Since rsemu 0.0.28 the board file says so (`glass = "normally-black"`,
rsemu#151) and the capture is the panel's.

### Board facts and how each was established

Black-box, from the published images running here: the registers they leave
programmed (read with `SafeU5::peek32`), the interrupts their vector tables
handle (a handler other than the default), the addresses they fault on
(`WLTEMU_FAULTS=1`), and what they draw. Addresses, enables and interrupt
numbers are RM0456 Rev 7's and `stm32u585xx.h`'s.

Common to both:

| fact | evidence |
|---|---|
| An STM32U5 **with the crypto blocks**, TrustZone on, 2 MiB of flash | the images use HASH and SAES (the U575 has neither), run Secure, and place code up to 0x0C1D0000; U585 vs. U5A5 etc. not settled [?] |
| TAMP in use | the firmware writes `TAMP_CR2` first thing; IRQ 4 (TAMP) is handled |
| USB on OTG_FS | IRQ 73 is handled by every image |
| GPDMA1 channel 12 feeds HASH at request 89 | Safe 5 bootloader: `C12TR2 = 0x459` (REQSEL 89, destination request), `HASH_CR = 0x62028` (SHA-256, DMAE, MDMAT); IRQ 84 (channel 12) handled by every image |
| SRAM1–3 unprivileged at the firmware's start [?] | firmware 2.8.3 runs its thread mode unprivileged on SRAM1/SRAM2 and, as its bootloader 2.1.8 and 2.1.10, never programs the GTZC, whose MPCBBs reset privileged with TZEN = 1 (RM0456 §5.4.6); later stages program them themselves. Our stand-in clears every `MPCBBz_PRIVCFGRx` (`t3::sram_unprivileged`; all 32 of SRAM3's since 2026-12-10) |
| Safe 5: the DMA2D a Secure master at the firmware's start [?] | 2.7.2 – 2.8.3 and bootloader 2.1.10 never program the TZSC, yet draw through the DMA2D into Secure SRAM; 2.1.16 and 2.8.7+ leave `SECCFGR1`–`3` = `0x000FFFFF`/`0x000001FF`/`0x007FFFFF`. Our stand-in sets `SECCFGR3.DMA2DSEC` only (`t3::TZSC_SECURE`) |
| Clock: SYSCLK = PLL1 at 160 MHz, from **HSI16** (M = 1, N = 10, R = 1) | `RCC_CR = 0x0300F505` (HSI16, HSI48, SHSI, PLL1 on; HSE off), `CFGR1 = 0xF`, `PLL1CFGR = 0x0004000E` (`PLL1SRC` = 10: HSI16, RM0456 §11.8), `PLL1DIVR = 0x00000809`; `SystemCoreClock` = 160 000 000 in the firmware. Bootloaders 2.1.16/2.1.18 and firmware 2.8.9+ set it up; bootloader 2.1.10 and firmware 2.8.3/2.8.7 do not, so the boardloader leaves it so [?], and our stand-in does (`t3::CLOCK_T3B1`) |

Safe 5 (T3T1):

| fact | evidence |
|---|---|
| Display: an **ST7789-class** controller [?] on FSMC NE1, 8-bit, D/CX on A16 | `FMC_BCR1 = 0x80001081`; commands at `0x60000000`, data at `0x60010000`; the set-up at `0x0C052D24` of 2.13.1 writes TEON 00, MADCTL 00, COLMOD 05, CASET/RASET 0–239, PORCTRL 0C 0C 00 33 33 |
| The FSMC pins are the Model T's | GPIOD AFRL/AFRH = `c0cc00cc`/`cc00c000`, GPIOE AFRH = `00000ccc` (AF12) |
| Panel TE on **PD12** | EXTICR4 = 3 (line 12 from port D), RTSR1 bit 12, EXTI12 (IRQ 23) handled; with no edges the firmware never draws |
| Touch: an FT6x06-class part [?] at **0x38 on I2C1** (PB6/PB7, AF4, open drain) | the bootloader's `I2C1_CR2.SADD = 0x70`; with nothing there it stops on "Touch screen panel was not loaded properly"; with rsemu's FT6x06 it goes on |
| Touch /INT on **PC4** [?] | input with pull-up, EXTICR2 = 2 (line 4 from port C), rising edge, as on the Model T; IRQ 15 (EXTI4) is *not* handled, so it is polled |
| OPTIGA at **0x30 on I2C3** (PC0/PC1, AF4, open drain) | `I2C3_CR2.SADD = 0x60`; with nothing there the firmware stops on "Cannot initialize optiga" (`optiga_init`); with rsemu's model it goes on |
| OPTIGA reset (or supply) on **PB1** [?], PF13 (open drain) held low with it | from the image's code (2.13.1, `0x0C05C45C`): as on the Safe 3 rev. B, with PB1 in PE13's place |
| I2C2 (PB13/PB14, AF4) is set up | it is enabled and its pins configured; no transfer seen before the firmware stops. The haptic driver is the likeliest part [?] |
| Backlight PWM on **PE1** [?] | PE1 on AF14 with TIM17 clocked (APB2ENR bit 18) |
| PC5, PC14: outputs held high | function unknown [?] |
| SDMMC1 | IRQ 78 has a handler; nothing configured was seen. The Safe 5 has no card slot that we know of [?] |

Safe 3 rev. B (T3B1):

| fact | evidence |
|---|---|
| Display on **SPI1**: PG2 (SCK), PG4 (MOSI), AF5; master, 8-bit, 128-byte transfers | `SPI1_CFG1 = 0x30000007`, `CFG2 = 0x20420000`, `CR2.TSIZE = 128` (a page of a 128×64 OLED: SSD1306-class [?]); no SPI interrupt is handled, so it is polled |
| The select is the SPI's own NSS | `CFG2 = 0x20420000`: SSOE, MASTER, COMM = 01 (simplex transmit); on rsemu's transactional bus, chip select 0 |
| OLED **D/C on PC8** | of the outputs the firmware drives around its transfers (PG5, PG8, PC8, PE13, PF13), PC8 is the one that gives a picture: every screen reads with the SSD1306 command set and the default mounting. PG8 (high) is the OLED's reset or supply line [?], not wired |
| OPTIGA reset (or supply) on **PE13** [?], PF13 (open drain) held low with it | from the image's code (2.13.1, `0x0C0590DC`): the OPTIGA's start-up makes PF13 an open-drain output and drives it low, then PE13 low for 10 ms and high, and waits 20 ms. Wired to the part by a stop-gap (*Stop-gaps in wltemu*) |
| OPTIGA at **0x30 on I2C1**: PG13 (SDA), PG14 (SCL) [?], AF4, open drain | `I2C1_CR2.SADD = 0x60`; GPIOG AFRH = `04400000`, OTYPER bits 13/14; I2C1 is the only I2C either image handles |
| Buttons on **PC11** (left) and **PD10** (right), to ground [?] | inputs with pull-ups; left floating, both bootloaders stay in their menu ("BOOTLOADER 2.1.18 … CONNECT", as with a button held at power-on); pulled up, they start the firmware. Which is left and which right: right moves on in every screen of the scenarios, and both together select |
| PA5 on AF1 with TIM2 clocked | a PWM, function unknown [?] |

### Stop-gaps in wltemu

- **The OPTIGA's reset pin** (`board::ResetPin`, since 2026-12-09; PE13
  on the Safe 3 rev. B, PB1 on the Safe 5, PD9 on the rev. A): rsemu
  0.0.29's `infineon.optiga` has no reset or supply input. Between slices
  of at most a millisecond the board reads the pin as a debugger would
  (`MODER` an output, `ODR` low) and, while it is low, gives the part a
  warm reset through its `SOFT_RESET` register (0x88), which the model
  documents as the same reset as the pin's. Needed by a firmware that
  starts the OPTIGA twice (after installing its bootloader, above); the
  firmware drives the pin low for 10 ms, so a millisecond's look does not
  miss it. Goes when the model takes a reset input (*rsemu work*).
  **Still needed on rsemu 0.0.30** (2026-12-10). 0.0.30's model has an
  active-low `rst` and a `vcc` input (rsemu#221). Wired in the board files
  instead (`wire gpiod.p9 -> optiga.rst`, with and without
  `pull = "up"`, with and without the tap), the Safe 3 rev. A's 2.13.1 on
  2.1.16 still stopped on "Cannot initialize optiga":
  - debug reads every 200 µs show PD9 driven low (`ODR` = `IDR` bit 9 = 0)
    from 4794.6 to 4804.6 ms, before the second start;
  - the second frame-0 `OpenApplication` is still answered as a repeat
    (`80 00 00 0c ec`).

  With the stop-gap it is answered. Reported on rsemu#221. On the U5
  boards a wire could not be told from no wire: the Safe 3 rev. B's
  2.13.1 on 2.1.16 has its second `OpenApplication` answered even with
  neither the wire nor the stop-gap (why is not established). So the stop-gap stays on all
  three boards.

  **Why, found on rsemu 0.0.31** (2026-12-10; 0.0.31's OPTIGA model is
  0.0.30's, byte for byte): the wire never reaches the part. A built
  `stm32f427` with `wire gpiod.p9 -> optiga.rst`, PD9 made an output and
  driven low by ordinary bus writes (`IDR` reads it low), leaves
  `Optiga::held_in_reset()` false. The model's `Device::sink` builds the
  `rst`/`vcc` sink on the fly, and rsemu's realizer keeps only a weak
  reference to a sink (its own comment says such a sink is dead at once).
  Filed as [rsemu#232](https://github.com/rsemu/rsemu/issues/232); the
  same on rsemu's master. The Safe 3 rev. A's `bootloader-update.wlt` with
  the wire and without the stop-gap still fails (the updated 2.13.1 never
  answers `Features`), so the stop-gap stays on all three boards until
  #232 lands.

  **Fixed in rsemu 0.0.32** (2026-12-10): the stop-gap is gone. The three
  board files wire the pin to the part (`wire gpiod.p9 -> optiga.rst`
  on the Safe 3 rev. A, PE13 on the rev. B, PB1 on the Safe 5, each
  pulled up until the firmware drives it [?]). A built Safe 3 rev. A board
  with PD9 made an output and driven low has `Optiga::held_in_reset()`
  true, and false again once PD9 goes high (the unit test
  `t2b1::tests::pd9_low_holds_the_optiga_in_reset`). With it, the
  `bootloader-update.wlt` of the Safe 3 rev. A and B and of the Safe 5
  pass (2.13.1 starts on the OPTIGA after its own bootloader install),
  and the five-scenario matrices are unchanged: Safe 3 rev. A 105 of 105
  on 21 releases, rev. B 85 of 90 (the five others 2.9.0's own crash).

Before that, none since rsemu 0.0.28. rsemu 0.0.27 placed the U5's I2C1–4, SPI1–3,
OTG_FS, GPDMA1's request lines (HASH at request 89), TAMP and SAES
(rsemu#149); 0.0.28 fixed the last three this board worked around: the
OPTIGA's HMAC authorization (rsemu#155, re-framed by `tap.rs` before), the
U5's CRS (rsemu#156, placed by the board files before) and the IPS glass
(rsemu#151, the capture complemented before). Each fix was checked in the
0.0.28 source before its stop-gap went.

The OPTIGA is rsemu's model, minted from the machine seed; the firmware
provisions what it needs on it at first boot (above).

## Safe 3 rev. A (T2B1)

`machines/trezor-t2b1.board` on rsemu's `stm32f427`; `src/wallet/trezor/t2b1.rs`
(the Model T's flash layout from `t2.rs`, the shared OLED initialisation from
`t3.rs`), `tests/trezor_t2t1.rs`. Status in the catalog: **Runs**. Learned
black-box from firmware 2.13.1 and bootloaders 2.1.18 and 2.1.4 on
2026-12-06.

### Boot

As the Model T's (*Model T, Boot*): the bootloader (`TRZB`, tag `T2B1`,
header 0x400) in sector 5 at `0x08020000`, the firmware's vendor header
(0x200 bytes) at `0x08040000`, its vector table at `0x08040600` after the
`TRZF` header, the image past 768 KiB at `0x08120000`; our boardloader
stand-in in sector 0. The bootloader's reset vector (`0x0802F5F1` in
2.1.18) and the firmware's (`0x08051655` in 2.13.1) fall in their code
with these bases, and 2.1.18 verifies and starts 2.13.1 placed so.

The stand-in leaves (`t2b1::handoff`): the Model T's clock tree, the
GPIO, CCM and RNG clocks, the RNG running, the FPU on; the OLED's pins and
SPI4 as 2.13.1 leaves them, and the 25-byte panel initialisation the Safe
3 rev. B's firmware sends (2.13.1 here sends the same bytes: `WLTEMU_SPI`
with SPI4 made transactional for the observation), with D/C low and the
select down; then SysTick at 1 ms. Bootloader 2.1.18 needs none of the
display part. **Bootloader 2.1.4** (named by 2.6.3–2.8.0) needs both:

- it never sets up the display (SPI4 unclocked, its pins at reset) and
  polls SPI4 for good (9 million reads in 3 s); with the OLED left up it
  draws;
- it then waits in a loop touching no peripheral for good; with SysTick
  left running (1 ms) it goes on and starts the firmware. So the
  boardloader presumably leaves SysTick running [?].

Since 2026-12-10 the stand-in enters the next stage (the bootloader, or on
direct boot the firmware) with `FAULTMASK` set (`direct::image_masked`),
as the real chain hands over. From the image's code: the jump of
bootloaders 2.1.4 (`0x0802D646`), 2.1.16 (`0x0802C218`) and 2.1.18
(`0x0802F2C8`) runs `cpsid f` first (2.1.16 and 2.1.18 also stop SysTick,
`SYST_CSR` = 0), and the reset handlers of all three (`0x0802F67A` in
2.1.18) and of firmware 2.6.3, 2.8.7 and 2.13.1 (`0x080516CC`) end their
RAM set-up with `cpsie f`. With SysTick left running and the entry
unmasked, the first tick could land while a reset handler still zeroes
RAM, the Model T's race (*Direct boot of 2.4+*). That the boardloader
itself sets `FAULTMASK` stays an inference [?]: no boardloader is
published (*Open questions*).

### Board facts and how each was established

Black-box, from the published images running here: the registers they
leave programmed (`WLTEMU_PEEK`), what they draw, and what stops them when
a part is missing. Addresses and alternate functions are RM0090's and the
STM32F427 datasheet's.

| fact | evidence |
|---|---|
| An STM32 **F42x/F43x** (F427 here [?]) | the initial SP in CCM RAM (`0x10002800`); SPI4 and OTG HS in use; 2.13.1 programs `RCC_PLLCFGR = 0x2F415A04`, the Model T's 180 MHz (from an 8 MHz HSE, as there); an F401/F411 has SPI4 but no CCM or OTG HS, an F405/F407 no SPI4 |
| Display on **SPI4**: PE2 (SCK), PE6 (MOSI), AF5; master, PCLK/16 | GPIOE `MODER = 0x2120`, `AFRL = 0x05000500`; `SPI4_CR1 = 0x15C`, `CR2 = 0x4` |
| OLED select on **PE4**, D/C on **PD0**, RESET on **PD1** [?] | PE4, PD0, PD1 are the outputs the firmware drives around its transfers (`ODR`: PE4 high, PD1 high between them); with D/C on PD0 every screen reads with the SSD1306 command set |
| The OLED: SSD1306-class [?], 128×64, mounted turned (A1, C8) | the command set fits, the 25-byte initialisation above; the part is not read off a board |
| OPTIGA at **0x30 on I2C2**: PB10 (SCL), PB11 (SDA), AF4, open drain | GPIOB `AFRH = 0x00004400`, `OTYPER` bits 10/11; I2C2 the only I2C clocked; with nothing there the firmware stops on "Cannot initialize optiga" |
| PD9: the OPTIGA's reset or supply [?] | from the image's code (2.13.1, `0x08048F50`): the OPTIGA's start-up drives it low for 10 ms, then high, and waits 20 ms. Wired to the part by a stop-gap (*Safe 5 and Safe 3 rev. B, Stop-gaps in wltemu*) |
| Buttons on **PC10** (left) and **PE15** (right), to ground [?] | inputs with pull-ups (`PUPDR`); floating, the bootloader stays in its menu ("CONNECT"); right moves on in every scenario screen, both together select |
| USB on **OTG HS** (`1209:53C1`) | the shared host on the machine's `usbhs` enumerates it; `Features` says model "Safe 3", internal_model `T2B1` |
| PC6 on AF3 with TIM8 clocked | a PWM (TIM8_CH1), function unknown [?] |

The I2C link is the MCU file's `transactional` one here (an edit of
`i2clink`), so the board's OPTIGA tap (`trezor/tap.rs`, a trace since
rsemu 0.0.28) sits on the named bus `i2c2`.

### What runs (rsemu 0.0.28, 2026-12-07)

| firmware | bootloader | result |
|---|---|---|
| 2.11.0 – 2.13.1 | 2.1.16, 2.1.18 | lock screen ("Trezor Safe 3"), USB configured, the wire protocol |
| 2.8.7 – 2.10.0 | 2.1.8 named, not published (404); `bootloader auto` gives 2.8.0's 2.1.4 | each installs the 2.1.8 it carries at its first start, then lock screen, USB, the wire protocol (since 2026-12-09: before, our stand-in left no board-capabilities block and they stopped on "Incompatible embedded bootloader"; *Firmware that installs its own bootloader*) |
| 2.6.3 – 2.8.0 | 2.1.4 | lock screen, USB, the wire protocol: since rsemu 0.0.28 (#182, below) |

Scenarios (`scenarios/trezor-t2b1/`: the rev. B's five, the model and
font renamed; the font started as a copy of `trezor-t3b1.glyphs`, the
OLED's pictures being the same bitmaps). `wltemu matrix --versions all
--jobs 4`, rsemu 0.0.28, 2026-12-07, every release in the manifest, the
prefix cache on (2647 s of wall time; host time per run, the host shared
with other work):

| firmware | bootloader | onboarding | restore | passphrase | sign-message | sign-btc |
|---|---|---|---|---|---|---|
| 2.11.0 – 2.13.1 (10 releases) | 2.1.16 / 2.1.18 | **pass** (1.5–3 min) | **pass** (7–10.5 min) | **pass** | **pass** | **pass** |
| 2.6.3, 2.6.4, 2.7.0, 2.7.2, 2.8.0 | 2.1.4 | **pass** (1.5–2.5 min) | **pass** (7–10.5 min) | **pass** | **pass** | **pass** |
| 2.8.7 – 2.10.0 (7) | 2.1.4 (2.8.0's; 2.1.8 is not published), replaced by their own 2.1.8 at first start | **pass** (1–1.5 min) | **pass** (5–6 min) | **pass** | **pass** | **pass** |

**Re-run on rsemu 0.0.30** (2026-12-10, `--versions all --jobs 3`, the
prefix cache on, 4189 s). The font is a copy of the rebuilt rev. B font,
as before. The manifest lists 21 releases, 2.6.3 – 2.13.1; 2.9.0 runs
here, since its first-boot crash is in the U5 boards' flash code.
**98 of 105** pass in that run. The 7 failures were the onboarding on
2.6.3 – 2.9.1: word-face `q` and `z`, and a boxed `q`, which the font
had not met. With those learned, all 7 were re-run and passed. So
**105 of 105**. **Re-run on rsemu 0.0.31** (2026-12-10, `--versions all
--jobs 3`, the prefix cache on, 3652 s): **105 of 105** in one matrix
run, the font untouched. **Re-run with the stand-in entering the
bootloader with `FAULTMASK` set** (rsemu 0.0.32, 2026-12-10, `--jobs 3`,
an empty prefix cache for the new build, 3705 s): **105 of 105**.
**Re-run on rsemu 0.0.33** (2026-12-13, its clock-tree change, `--versions
all --jobs 3`, the prefix cache on, 4286 s on a loaded host): **105 of
105**, the font untouched. **Re-run on the rsemu 0.2 crates** (2026-12-14,
`--versions all --jobs 3`, 4720 s): **105 of 105**.
`bootloader-update.wlt` passes too, with the OPTIGA
reset stop-gap (*Stop-gaps in wltemu*).

70 of the 70 runnable runs pass. The 2.8.7 – 2.10.0 row is of 2026-12-09
(rsemu 0.0.29, `bootloader auto` borrowing 2.8.0's bootloader, *Firmware
that installs its own bootloader*): with 2.13.1 again, 40 of 40, `--jobs
2`, an empty prefix cache, 1748 s of wall time. `bootloader-update.wlt`
(2.12.5 on 2.1.16 to 2.13.1, which installs its 2.1.18) passes too. Three first failed on the scenarios or
the font, not the emulation, and pass since:

- 2.6.x let a right press on "RECOVER WALLET" 2/2 pass unseen now and then,
  so `recover-abandon.inc`'s three fixed presses reached the word-count
  carousel and moved it off 12; it now presses on until the title reads
  "NUMBER OF WORDS" (and, after the count, until "WORD 1 OF 12").
- 2.6.x title the backup check "SELECT 2ND WORD": the font lacked the
  title face's `N`; 2.6.3's words wanted an `x`.
- 2.13.0's check offered "project": the carousel's bold face draws `j` as
  two blobs, its stem and a one-pixel hook; the stem is learned as `j` and
  the hook as a space, which the text match ignores. (The rev. B's font
  has the same three glyphs.)

What the scenarios found about the emulation: nothing. The OPTIGA (rsemu's
model, the tap a trace only), USB on OTG HS, flash storage and the OLED
behaved as the firmware and the host expect, on the 2.1.4 bootloader's
releases too.

Earlier, on rsemu 0.0.27 with the rsemu#155 stop-gap (2026-12-06), 2.11.1,
2.12.5 and 2.13.1 passed all five, with `checkpoint restored`
(docs/automation.md, *Prefix states*) with no prefix cache, with an empty
one and with it filled, in 1152 s, 474 s and 159 s of wall time.

**rsemu#182** (filed 2026-12-06, fixed in 0.0.28): on the transactional
I2C link, rsemu 0.0.27's
`st.i2c` (v1) ignores `CR1.POS`, so RM0090's two-byte receive (POS and
ACK, address, clear ADDR, clear ACK, wait for BTF, STOP, read DR twice)
ends after one byte and `BTF` never sets. Found with the OPTIGA tap: on
2.13.1 every read of the part's `DATA_REG_LEN` (register 0x81, 2 bytes)
returns one byte, 11 times over, before the firmware goes on without it;
2.6.3–2.8.0 give up. Reproduced by driving I2C2 from the host (the issue
has the sequence); on the `wired` link the same firmware reads both bytes
and goes on, to stop on "derive_key_set failed", the rsemu#155 that the
tap cannot fix up on that link. 0.0.28 honours `POS` (checked in its
`st.i2c` source) and MACs the authorization once (#155): 2.6.3–2.8.0 run
everything, above.

## rsemu work

- Safe 3 rev. A and B, Safe 5: `infineon.optiga` had no reset (or supply)
  input, so a firmware that resets the part by its pin keeps talking to a
  part with a stale link layer (*Firmware that installs its own
  bootloader*): [rsemu#221](https://github.com/rsemu/rsemu/issues/221),
  in 0.0.30 (`rst`, `vcc`). A board wire to `rst` does not reach the part:
  the model builds its `rst`/`vcc` sinks on the fly and the wire keeps a
  weak reference, dead at once
  ([rsemu#232](https://github.com/rsemu/rsemu/issues/232)), fixed in
  0.0.32: the boards wire the pin, and the stop-gap `board::ResetPin` is
  gone.
- Safe 5: `st.gpdma`'s burst counters (`u8`) overflow on a linear
  channel's 256th beat, a panic in a build with overflow checks (a debug
  `wltemu`, `cargo test`): firmware 2.8.9 hits it within its first second
  ([rsemu#242](https://github.com/rsemu/rsemu/issues/242), filed
  2026-12-10), fixed in 0.0.33: a debug build's
  `a_safe_5_release_installs_its_bootloader` (2.8.9 over 2.1.16) passes
  (2026-12-13), and the test no longer asks for `--release`.
- Safe 7: [rsemu#229](https://github.com/rsemu/rsemu/issues/229), an
  STM32U5G9-class machine, in 0.0.31 (`stm32u5g9-tz`);
  [rsemu#236](https://github.com/rsemu/rsemu/issues/236): the U5's
  LPTIM1/3/4, the 4 MiB part's flash registers past `+0xFC` and RAMCFG,
  in 0.0.32 (the board's RAM stop-gaps are gone);
  [rsemu#238](https://github.com/rsemu/rsemu/issues/238) (the crystal as
  `param hse-hz`), [rsemu#239](https://github.com/rsemu/rsemu/issues/239)
  (the nPM1300) and [rsemu#240](https://github.com/rsemu/rsemu/issues/240)
  (SYSCFG and GPIOJ), in 0.0.33: the ten crystal edits are one `hse-hz`
  edit, the SYSCFG/GPIOJ stand-ins are gone, the PMIC is rsemu's;
  open (filed 2026-12-13): [rsemu#247](https://github.com/rsemu/rsemu/issues/247)
  (I2C5 and I2C6 not mapped; stop-gap in the board file),
  [rsemu#248](https://github.com/rsemu/rsemu/issues/248) (the ST7701S DSI
  panel), [rsemu#249](https://github.com/rsemu/rsemu/issues/249) (the
  DRV2624/2625 haptic driver),
  [rsemu#250](https://github.com/rsemu/rsemu/issues/250) (the STWLC32
  wireless-power receiver).
  #264, #265, #267, #268, #269 and #270 are in the 0.2 crates (round 10:
  their stop-gaps are gone but record 0's). Open:
  [rsemu#272](https://github.com/rsemu/rsemu/issues/272) (the TROPIC01's
  firmware version and update; record 0 withheld until it is fixed).
- Safe 5 and Safe 3 rev. B: rsemu#147 (ST7789 `COLMOD`), #148 (HASH under
  DMA) and #149's U5 I2C, SPI, OTG_FS, GPDMA requests, TAMP and SAES are in
  0.0.27; #151 (ST7789 glass polarity), #155 (OPTIGA HMAC authorization)
  and #156 (U5 CRS) in 0.0.28, their stop-gaps removed.
- Model One: rsemu#157 (`dwc2` `DCTL` reset value on the F2/F4), in 0.0.28,
  its stop-gap removed.
- Model T 2.5.x colours: rsemu#150 (`RAMCTRL.ENDIAN`), in 0.0.27.
- Safe 3 rev. A: rsemu#182 (`st.i2c` v1 ignores `POS` on the
  transactional link; 2.6.3–2.8.0 were blocked), in 0.0.28. Model T and
  Safe 3 rev. A: rsemu#153 (the F427's core re-rated to the 180 MHz the
  firmware programs), in 0.0.28.
- Model T 2.9.4: rsemu#206 (the v7-M core loaded `FPSCR` from `FPDSCR` on
  exception entry, not at the handler's first FP instruction), in 0.0.29;
  `sign-btc.wlt`'s wait before CONFIRM removed.
- Done, in 0.0.25: Model One rsemu#94, #96, #98, #107; Model T #101, #102,
  #99 (TE), #116; the TrustZone-enabled U585 #117.
- OPTIGA Trust M (Infineon's public protocol and command docs), TROPIC01
  (Tropic Square's public docs), FT6x06-class touch.

## Open questions

- Every `[?]` above, and the Model One's MCU marking from a board photo.
- Model One 1.3.6–1.4.2 leave `GCCFG = 0` (`PWRDWN` clear: "Power down
  active", RM0033) after their USB init, yet work on the device: whether
  they write `GCCFG` before their core reset and it survives one on the
  silicon, or the F2's transceiver works without `PWRDWN`, is not
  established (it matters only if rsemu starts acting on `PWRDWN` for the
  F2/F4; noted on rsemu#157).
- Model One releases before 1.6.1 carry no bootloader, and the bootloaders
  they shipped with (1.2.x/1.3.x) are not published; 1.4.0 (carried by 1.6.1)
  is the oldest one available.
- Model T: what its boardloader really hands over (the stand-in's table is
  what bootloaders 2.0.2–2.1.16 were seen to need; that it leaves SysTick
  running, and at what rate, is inferred from bootloaders 2.0.2 and 2.0.3
  waiting on a tick they never start, *Version matrix*), and that it
  enters the bootloader with `FAULTMASK` set as the bootloader enters the
  firmware (inferred from every bootloader's reset handler ending in
  `cpsie f`); PD12 (TE), PC4
  (touch /INT) and PC5 against a schematic or teardown; the touch panel's
  mounting transform.
- **No boardloader image to settle the stand-in's hand-over from**
  (checked 2026-12-10): Trezor's data tree (`trezor/data`, every path
  listed through GitHub's API) has bootloaders and firmware only, no
  boardloader for any model, and no published firmware or bootloader
  image names one (no `boardloader` string in 2.13.1 of the Model T, the
  Safe 3 rev. A and B, the Safe 5 and the Safe 7, nor in their latest
  bootloaders). So what the stand-in leaves stays inferred from what the
  stages after it need, and keeps its `[?]`: SysTick running at the
  boardloader's hand-over (the Model T's bootloaders 2.0.2 / 2.0.3, the
  rev. A's 2.1.4, the Safe 5's 2.1.9 and the rev. B's 2.1.8 wait on a tick they never start),
  `FAULTMASK` set at it (every bootloader's and firmware's reset handler
  ends with `cpsie f`, and every bootloader's own jump runs `cpsid f`,
  the same hand-over one stage on), and of GTZC1's TZSC only
  `SECCFGR3.DMA2DSEC` (the one bit a stage was seen to need; the others
  are invisible to every stage that runs Secure, *The TZSC the boardloader
  leaves*).
- Safe 5 and Safe 3 rev. B: the exact MCU part and its crystal; what the
  boardloader leaves (GTZC, SAU, option bytes) and what a factory writes
  into the secret area and the OPTIGA beyond what the firmware provisions
  itself (an erased area and a fresh part are enough for 2.13.1); the Safe
  5's I2C2 part (haptic driver?), backlight, PC5/PC14 and whether SDMMC1 is
  fitted (Features says `sd_card_present: true`); the Safe 3's OLED
  controller part and its reset/supply pins; whether releases after 2.13.1
  need THP. Every `[?]` in their board files.
- Safe 3 rev. A and B, Safe 5: what the boardloader's board-capabilities
  block holds besides the model and its version (the firmware skips tags it
  does not know), the entries' order, and the boardloader's real version;
  whether PD9 / PE13 / PB1 are the OPTIGA's reset or its supply switch, and
  PF13's part in it; that the boardloader leaves the clock at 160 MHz (the
  rev. B's 2.8.3/2.8.7 and bootloader 2.1.10 rely on it, *Firmware that
  installs its own bootloader*); where the rev. B 2.8.3's UsageFault
  (INVSTATE) after its OPTIGA start comes from.
- Safe 3 rev. A: the exact MCU part (an F42x/F43x), the OLED controller,
  PE4/PD0/PD1 and the buttons against a board, PC6's function,
  whether the boardloader leaves SysTick running (bootloader 2.1.4 needs
  it, *Safe 3 rev. A, Boot*) and sends the panel the same 25 bytes as the
  firmware.
- Safe 7 MCU part (STM32U5G9-class [?]); the panel's controller
  (ST7701S-class from its init sequence [?]) and the touch controller's
  part and interrupt pin; the haptic driver (DRV2624/2625-class [?]) and
  the part at 0x61 on I2C2 (the STWLC32 [?]); the BLE part (an nRF52832
  [?], from its image's vector table) and its pins: PG0 its reset and PE15
  its bootloader strap (and P0.14) [?], P0.29 to PE11 and P0.25 to PE7 [?]
  (*Safe 7: the BLE co-processor*); what the firmware waits for after its
  first exchange with the application; whether PD10 is the OPTIGA's
  reset or its supply switch, and what PD14 is; the TROPIC01's GPO;
  which batch a unit's TROPIC01 is from, and its configuration and
  firmware versions as shipped (*Safe 7: round 10*); the Trezor Host
  Protocol (THP), which no source this project may read specifies; what the boardloader leaves (the RTC
  clock, and `NSACR` = 0xC00, which the firmware needs, *On rsemu
  0.0.33*); the board-capabilities block's place (`0x0C00BF00` [?]); the
  `TRZQ` header's fields at +0x20 and +0x28; the HSE (32 MHz, inferred
  from the PLL set-up and the 160 MHz SysTick [?]); the battery state a
  real device reports; whether PE5 is the side button; how a factory
  pairs the TROPIC01 (its pairing keys) and what it writes into the
  secret area.
- Safe 5 and Safe 3 rev. B: that the boardloader leaves SysTick running
  at 1 ms (the Safe 5's bootloader 2.1.9 and the rev. B's 2.1.8 wait on
  it; 2.1.6, 2.1.8 and 2.1.9 hold no SysTick
  register address, *Firmware that installs its own bootloader*). (Whether a device on 2.1.16 accepts 2.7.2 – 2.8.3, and why
  2.7.2 – 2.8.1 install no 2.1.6 over a later bootloader, are settled
  there: their monotonic version.)
- On the U5 boards the second `OpenApplication` succeeded even with no
  OPTIGA reset at all (before rsemu#232 was fixed); why is not
  established.
- The glyph fonts live outside the repository and can be lost (the Safe 5's
  was, 2026-12-10): a way to keep them reproducibly (re-learnable from a
  scripted tour) would make the matrices repeatable on another machine.

## Safe 7 (T3W1): inventory (2026-12-06)

No board yet. What the published 2.13.1 image shows, read as data (the
Safe 3 rev. A's column, from the same day, before its board was built):

| | Safe 3 rev. A (T2B1) | Safe 7 (T3W1) |
|---|---|---|
| image | `TRZV` + `TRZF` (code at +0x600), model tag `T2B1`, 1.5 MiB | `TRZV` + `TRZF`, then at +0x800 a `TSEC` image tagged `T3W1` (a secure monitor [?]); the later `TRZV`/`TRZF` hits (+0x3094, +0x9DBEC) are those magics inside code, not headers (2026-12-10); 2.3 MiB |
| MCU | an **STM32F4 with CCM RAM** (initial SP `0x10002800`; RCC `0x40023800` and the flash interface `0x40023C00` among its literals; reset vector `0x08051655`, so the firmware runs from `0x0804xxxx` as on the Model T); F427/F429 like the Model T [?] | an **STM32U5-class** part: RCC at `0x46020C00` and its Secure alias `0x56020C00` among the most used literals, both Non-secure (`0x4xxxxxxx`) and Secure (`0x5xxxxxxx`) peripheral aliases; which U5 (the U5G with its larger SRAM and display blocks?) is not settled [?] |
| bootloader | published: `bootloader-t2b1-2.1.16.bin`, `-2.1.18.bin` answer at data.trezor.io | `bootloader-t3w1-2.1.17.bin` (what the manifest names): 404, not published |
| can it boot here | yes: built the same day (*Safe 3 rev. A (T2B1)* above): the F4 machine, the OLED on SPI4, the OPTIGA on I2C2 | not without a bootloader: direct boot would also have to stand in for the secure monitor's hand-off. TROPIC01 and BLE parts on top |

**Re-evaluated on rsemu 0.0.30 (2026-12-10).** Still no board, and none is
honest yet: the MCU is not one rsemu has.

- **Bootloader 2.1.16 is published** (`bootloader-t3w1-2.1.16.bin`,
  256 KiB, HTTP 200; 2.1.14, 2.1.15, 2.1.17 and 2.1.18 answer 404). It is
  what 2.11.0 and 2.11.1 name. Later releases name 2.1.17 and would run
  on it as the other models' do. Its header is a new format: `TRZQ`, the
  tag `T3W1` at +4, version 2.1.16 at +12, `0x4000` at +0x1C, `0x3C000`
  at +0x24, and `0x0C3C0000` at +0x28. That last value is a Secure flash
  address only a 4 MiB part has.
- **The MCU is a larger STM32U5 than the U585** (RM0456 Rev 7 memory map):
  - the secure monitor's initial SP is `0x300D71D8`, past the U585's last
    SRAM byte (`0x300C0000`);
  - the Non-secure image's SP is `0x20263000`, and some forty vector-table-like
    blocks point at `0x201A0200`, the start of SRAM5 on the U59x/5Ax/5Fx/5Gx;
  - the bootloader references the LTDC, the DSI host, GFXMMU and the GTZC's
    MPCBB5 and MPCBB6 blocks (literal counts, a hint only); the firmware
    references the same and JPEG.

  MPCBB6, GFXMMU and JPEG point at an **STM32U5G9-class** part [?].
  `stm32u585-tz` would have to be edited out of shape to stand in for it
  (memory map, SRAM, display path), which would not be the device. Filed
  as [rsemu#229](https://github.com/rsemu/rsemu/issues/229).
- **TROPIC01**: in rsemu 0.0.30 (`dev-tropic01`, rsemu#69). The firmware
  names it (`tropic_ping`, `tropic_certificates`, `tropic_pin_stretch`,
  ...). Which SPI and pins carry it is not established [?].
- **BLE**: the image carries a Zephyr build for the radio
  (`zephyr/subsys/bluetooth/host/hci_core.c`, `nrf_get_version`), so an
  nRF52-class part [?]. rsemu 0.0.30 has `nrf52832` and `nrf52840`
  machines; which part it is and its link to the U5 (a UART, from the
  LPUART1/USART literals [?]) are not established.
- Also named in the image: a fuel gauge, haptics, NFC. Not looked into.

### Bring-up on rsemu 0.0.31 (2026-12-10)

rsemu#229 landed in 0.0.31 as `stm32u5g9-tz`. A bring-up board is in:
`src/wallet/trezor/t3w1.rs`, `machines/trezor-t3w1.board`, catalog
status still **Planned** (no screen).

**Flash layout**, black-box (strings and pointers read as data, the
vector tables, and running the images):

| what | where | evidence |
|---|---|---|
| secret area | `0x0C000000`–`0x0C003FFF`, left erased | as on the U585 boards [?] |
| boardloader (our stand-in) | `0x0C004000`; SECBOOTADD0 edited to it | the bootloader holds `0x0C004000` as a literal (4 times) |
| board-capabilities block | `0x0C00BF00` [?] | a literal 9 times in bootloader 2.1.16, 11 in firmware 2.11.1; the place, not the format, is the inference |
| bootloader (`TRZQ`) | `0x0C01E000`, header `0x4000` (its length at +0x1C), vectors at `0x0C022000` | 187 pointers land on string starts with that base, at most 4 with any other page; the reset vector `0x0C033161` falls in its code. Its size, `0x3C000` at +0x24, ends it at the firmware |
| firmware | `0x0C05E000` (Secure) / `0x0805E000` (Non-secure) | 211 (Secure) and 10 357 (Non-secure) pointers of 2.11.1 land on string starts with that base, at most 24 / 1104 elsewhere. `TRZV` (0x400), `TRZF` (0x400), then a `TSEC` header at +0x800 and the secure monitor's vectors at +0xC00 (2.11.1: SP `0x300C3000`, reset `0x0C071759`); the Non-secure firmware's vectors at +0x28000 in 2.11.1 (SP `0x20263000`, reset `0x0808E5B9`), +0x38000 in 2.13.1 |

The `TRZQ` header: `TRZQ`, the tag `T3W1` at +4, the version at +12
(`02 01 10`: 2.1.16), the header length at +0x1C, the code length at
+0x24; what `0x218` at +0x20 and `0x0C3C0000` at +0x28 are is not
established. Firmware 2.11.1 carries 2.1.16 verbatim (at `0x1E9050`) and
2.13.1 carries **2.1.17** (at `0x2024E4`), the version 2.12.0 – 2.13.1
name and that is not published; 2.9.3 – 2.10.0 name 2.1.14 and 2.1.15,
not published either (2026-12-10).

**What the bootloader does on it** (2.1.16 with firmware 2.11.1):

1. Runs, Secure, from `0x0C033161`; clocks GPIOA–E, the RNG, the FSMC,
   RAMCFG, GTZC1/2 and the backup SRAM.
2. At 79 ms it bus-faults on `FLASH + 0x100` (`PRIVBB2R5`: the 4 MiB
   part's flash registers run to `+0x10C`, rsemu maps `0x100` bytes),
   then on RAMCFG (`0x50026100`, not in the machine) and on LPTIM1
   (`0x56004410`, not modelled). All three are filed as **rsemu#236**;
   the board maps plain RAM over them (stop-gaps naming the issue).
3. With RAM there it programs LPTIM1 and LPTIM3 (`CR` = 5, `CCR1` =
   16000, on HSI16 by `RCC_CCIPR3` = `0xA00` [?]: a 1 ms period), polls
   each timer's `ISR` bit 8 until a software timeout (about 1.1 s each),
   and then spins for good reading both timers' registers: a timebase
   built on them, by the look of it. RAM does not count, so it never
   leaves. Nothing outside the MCU has been touched by then: no panel,
   no I2C or SPI transfer, USB off.

So the Safe 7 waits on rsemu#236 (the U5 LPTIM). After that, in order:
the display (LTDC + DSI; the panel is not identified [?], rsemu's DSI
panels are the OTM8009A and NT35510, which would be a declared
stand-in), the touch controller, the OPTIGA's and the TROPIC01's buses
(rsemu has both parts), the BLE co-processor (an nRF52-class part [?]
on a UART [?]; rsemu has `nrf52832`/`nrf52840` machines, or a declared
protocol-level stand-in), and the power parts. `WLTEMU_T3W1_BOARD=<file>`
reads the board file at run time, so wiring can be tried without a
rebuild.

### On rsemu 0.0.32 (2026-12-10)

rsemu#236 landed: the board's RAM stop-gaps over LPTIM1/3, the flash
registers and RAMCFG are gone, and the bootloader runs on rsemu's own
models. What it needed next, and what it stops on now (bootloader 2.1.16
with firmware 2.11.1 or 2.13.1; the same on both):

1. **The RTC clock.** Bootloader 2.1.16 initialises the RTC
   (`RTC_ICSR.INIT`, then a 1000-tick wait on `INITF`) without selecting
   its clock (its `HAL_RTC_MspInit` is empty, from the image's code), so
   the stage before it, or the backup domain kept from an earlier boot,
   leaves `RCC_BDCR` with the LSE on, `RTCSEL` = LSE and `RTCEN`, and the
   RTC's register clock (`RCC_APB3ENR.RTCAPBEN`) on. Without them it
   failed `INITF` and restarted 3 s later, for good. The boardloader
   stand-in now leaves them (`t3w1::HANDOFF`); that it is the LSE is the
   bootloader's own choice (its RTC clock routine, run on another path,
   writes `RTCSEL` = 01) [?].
2. **The crystal.** The bootloader runs PLL1 on the HSE with M = 2,
   N = 10, R = 1 and counts 160 000 cycles a millisecond (its SysTick
   reload and its own cycles-per-ms variable, read with `WLTEMU_PEEK`): a
   160 MHz core on a **32 MHz HSE** [?]. On the machine's 16 MHz it ran at
   80 MHz and SysTick at 500 Hz, every timeout twice as long. The board
   edits the crystal and re-divides every fixed domain the MCU file
   derives from it (stop-gap, rsemu#238).
3. **The power button**, PE5, read with the MCU's pull-up, low = pressed
   (from the image's code); wired as a 1x1 keypad `power`, and in the
   catalog.
4. **The I2C buses** (the bootloader's bus table, from the image's code):
   I2C1 on PG13/PG14, I2C2 on PF0/PF1, I2C3 on PC0/PC1, I2C4 on
   PD12/PD13, I2C5 on PD0/PD1 [?] (pin order not settled). The PMIC is on
   I2C1 at 0x6B, its interrupt on PH13 [?].

**Where it stops: the nPM1300 PMIC** (Nordic; "npm1300 I2C error" in the
image). At a cold start (no boot command left at `0x30000000` by a
previous stage) the bootloader starts its power manager, whose first act
is to talk to the PMIC; with nothing at 0x6B its init fails, the power
manager reports nothing, and the bootloader takes the start as one it
should not power on for: it blinks (`LPTIM`-driven), and 3 s later
restarts with a boot command (`0x2_4EEE8828`) into its off path, which
waits 5 s for the BLE part's status ("Could not read BLE status"), 1 s
more, and restarts the same way, for good. No screen is drawn and USB
stays off. Holding the power button changes the path (a 2 s hold loop)
but not the outcome. rsemu has no nPM1300: filed as
[rsemu#239](https://github.com/rsemu/rsemu/issues/239).

**Direct boot** (no bootloader) now enters the firmware's secure monitor
at `+0xC00` past its `TSEC` header (the stand-in jumped to the header
before). 2.11.1's monitor wrote SYSCFG and GPIOJ, which the machine does
not map ([rsemu#240](https://github.com/rsemu/rsemu/issues/240); stop-gaps
in the board file: GPIOJ a real `st.gpio`, SYSCFG plain RAM), then runs,
talks on I2C4, and restarts every ~150 ms; not looked into further (the
PMIC is the likely cause [?]).

**`FAULTMASK` at the hand-over** (2026-12-10). The stand-in now enters the
next stage with `FAULTMASK` set (`direct::image_masked`), as the other
boards' does. From the image's code: bootloader 2.1.16's jump
(`0x0C024C68`) runs `cpsid f` first and stops SysTick (`SYST_CSR` = 0), and
its reset handler (`0x0C0331EE`) and the secure monitors' of 2.11.1
(`0x0C0717D6`) and 2.13.1 (`0x0C07369E`) end their RAM set-up with `cpsie
f`. The stand-in leaves no SysTick running here, so no tick could land
early; nothing seen changed (2.1.16 with 2.13.1, and 2.11.1 on direct boot,
as described above, re-run on the new build).

Next, in order: the nPM1300 (rsemu#239, or a declared stop-gap), then
whatever the bootloader asks for on its way to a screen: the haptic
driver and the STWLC32 wireless-charging receiver (both named in its
error strings), the BLE part (an nRF52-class part [?] answering a status
query), the display (LTDC + DSI, panel not identified [?]) and touch.

### On rsemu 0.0.33 (2026-12-13)

rsemu 0.0.33 releases #238 (the crystal is `param hse-hz`), #239 (the
nPM1300), #240 (SYSCFG and GPIOJ) and #242. The board takes them all: the
ten crystal edits are one `hse-hz` = 32 MHz edit, the SYSCFG/GPIOJ
stand-ins are gone, and the PMIC is rsemu's `nordic.npm1300` on I2C1 at
0x6B (a charged cell, 3.9 V [?], and VBUS present: the emulator is a device
on a USB cable). Catalog status **Boots**. What runs now (bootloader
2.1.16 with 2.13.1, and direct boot of 2.13.1 and 2.11.1, the same past the
bootloader):

1. **The bootloader passes its power check** and hands over to the
   firmware after about 1 s (`VTOR` 0x0C022000, then the secure monitor's
   0x0C05EC00); it draws nothing on the way, as the other models'
   bootloaders don't on a normal boot.
2. **The ~150 ms restart loop was the OPTIGA.** The secure monitor offers
   0x30 on I2C4, about twenty times in 40 ms, and with no answer wipes its
   RAM and restarts. 0x30 is the OPTIGA Trust M's address; rsemu's
   `infineon.optiga` on I2C4 answers, and the monitor opens its
   application (`OpenApplication` with the `GenAuthAppl` AID, answered
   `00 00 00 00`).
3. **The TROPIC01 on SPI2.** Next the monitor sends `AA` and `01 02 02 00
   2B 98` on SPI2: a Get_Response and a Get_Info_Req for the CHIP_ID, the
   TROPIC01's L1/L2 framing (datasheet Rev. A.11 §7.3). Its chip select is
   **PI0** driven as a GPIO output (`GPIOI_MODER` pin 0 = 01, idle high;
   `SPI2_CFG2` = 0x20400000, `SSOE` set but NSS not routed), held low
   across a Get_Response's status byte and the frame it reads in a second
   transfer, so SPI2 is `link = "wired"` and PI0 the part's `cs` (on the
   transactional link the part saw each transfer as a frame and answered
   `FF`s). rsemu's `tropic.tropic01` answers; its pairing keys are its
   defaults (blank) [?], which the firmware has not got to yet.
4. **The Non-secure FPU: the ~280 ms loop after it.** The monitor then
   starts the Non-secure firmware (`VTOR` 0x08096000), whose first FP
   instruction took a `NOCP` UsageFault (UFSR bit 19 in the Non-secure
   `CFSR`), and the monitor wiped its RAM and restarted. From the image's
   code: the monitor writes the Non-secure `CPACR` through its alias
   (0xE002ED88, `|= 0xF00000`) first thing at reset (0x0C073574) and sets
   `NSACR.CP10/CP11` only later, in its main (0x0C06D73A); the Non-secure
   reset handler (0x080B4AA8) never writes `CPACR`. While `NSACR.CP10` is
   clear the Non-secure `CPACR.CP10` is RAZ/WI (Armv8-M ARM, `CPACR`), so
   the early write is lost. On the device the firmware runs, so a stage
   before it must leave `NSACR` set: the boardloader stand-in now does
   (`t3w1::HANDOFF`, [?]).
5. **I2C5.** 1.4 s in, the Non-secure side touched 0x40009800 and
   bus-faulted: I2C5, which the U5G9 has and rsemu's machine does not map.
   Filed as [rsemu#247](https://github.com/rsemu/rsemu/issues/247) (I2C5
   and I2C6: base, IRQs 127-130, RCC `APB1ENR2` bits 6/7, from ST's CMSIS
   `stm32u5g9xx.h`); the board maps two `st.i2c-v2` there (stop-gap).
6. **What the Non-secure side looks for**, by bus (`WLTEMU_I2C`, with the
   address answered by a stand-in that prints what it is told):

   | bus | address | traffic | part |
   |---|---|---|---|
   | I2C1 | 0x6B | the PMIC driver's reads and writes, under interrupts | nPM1300 (rsemu) |
   | I2C2 | 0x61 | 16-bit register addresses: reads of 0x0092-0x009C (2 bytes each) and 0x008C, a write of 0x0090 = 01, polled | the STWLC32 wireless-charging receiver [?] (the bootloader names it); not modelled, [rsemu#250](https://github.com/rsemu/rsemu/issues/250) |
   | I2C3 | 0x5A | reads 0x00, writes 0x08, 0x1F, 0x20, 0x23, 0x27-0x29, then a waveform through 0xFD/0xFE/0xFF | a TI DRV2624/DRV2625-class haptic driver [?] (its RAM interface); not modelled, [rsemu#249](https://github.com/rsemu/rsemu/issues/249) |
   | I2C5 | 0x38 | reads 0x00, writes 0xA4 = 01, 0x80 = 40, 0x86 = 01, 0x87 = 0A | a FocalTech-class touch controller [?]; rsemu's `focaltech.ft6x06` stands in on the 380 × 520 glass, its INT on PG15 [?] (below) |

   The firmware takes the NACKs from 0x61 and 0x5A and goes on.

   The interrupt lines, from the EXTI the firmware leaves by 4 s
   (`EXTI_IMR1` = 0xA828, `EXTICR1`-`4`, `RTSR1` = 0x2808, `FTSR1` =
   0x8020): PC3 and PE11 rising, PH13 rising, PE5 falling (the button) and
   PG15 falling. **PH13 is the PMIC's**: answering 0x6B with a stand-in
   that prints what it is told, the firmware writes `GPIOMODE0` (0x0600)
   = 5, interrupt output, and inputs on GPIO1-4, so `pmic.gpio0` is wired
   to PH13 (the bootloader reads PH13 too). PG15 is wired as the touch
   controller's INT [?] (the only other falling-edge line; FocalTech's INT
   is active low). PC3 and PE11 are not identified (the TROPIC01's GPO, the
   BLE part's lines?).
7. **The display.** The firmware programs the LTDC for 380 × 520 (layer 1
   at the GFXMMU's first virtual buffer, 0x24000000, 32-bit pixels,
   `L1CFBLR` = 0x0C0005F3, `L1CFBLNR` = 0x208; Trezor's published 380 ×
   520), so the machine's `lcd-width`/`lcd-height` are edited to that, and
   sends its DSI panel this init sequence (logged with `WLTEMU_DSI=1` and a
   bring-up board naming an `orise.otm8009a` as the panel):
   `FF 77 01 00 00 13`, `EF 08`, `FF 77 01 00 00 10`, `C0 40 00`, `C1 0D
   02`, `C2 37 06`, `CC 18`, gamma `B0`/`B1`, `FF 77 01 00 00 11`, the BK1
   registers `B0`-`D0`, the GIP block `E0`-`EF`, `35 00`, `11`, `29`, then
   video mode. The Command2 bank selects (`FF 77 01 00 00 1x`) are Sitronix
   **ST7701S**'s, and `LNESET` (`C0 40`) gives (0x40 + 1) × 8 = 520 lines:
   an ST7701S-class controller [?] (black-box: no teardown photo or FCC
   internal photo of the Safe 7 was found, 2026-12-13). It reads no ID.
   rsemu has no ST7701S
   ([rsemu#248](https://github.com/rsemu/rsemu/issues/248)); the board names
   no panel and the picture is the LTDC's own scan-out, which is what a
   video-mode panel shows.
8. **Where it stopped: the BLE co-processor** (now running: *Safe 7: the
   BLE co-processor*, below). From about 1.7 s on, the
   Non-secure side sits in a kernel call waiting for a reply (a state
   machine with a 0x203-byte buffer and a timeout, 0x080967BC), with
   USART3 at 1 Mbaud (`BRR` = 0xA0 at 160 MHz) with RTS/CTS (`CR3` =
   0x301) and SPI1 enabled as a **slave** (`SPI1_CFG2.MASTER` clear): the
   nRF52-class BLE part's link [?], not modelled. What the firmware says
   on USART3 (`WLTEMU_UART=usart3`) is `06 09`, the Base64 of `00 0B 00
   00 00 01 00 01 00 00 A0 86 FE` and a newline, again every second or
   so: MCUmgr's SMP over a serial console (the `06 09` start marker, a
   length, the 8-byte SMP header with group 1, image management, command
   0, image state, read; an empty CBOR map; a CRC-16): it asks the BLE
   part's bootloader (MCUboot's serial recovery, or an SMP server) which
   image it holds, presumably to update it from the copy the firmware
   carries [?]. Nothing answers. The frame buffer stays zero (the screen
   black) through 40 s and USB stays off. Running the
   radio's own image (the firmware carries a Zephyr build) on rsemu's
   `nrf52840` machine beside the U5, or a protocol-level stand-in named as
   such, is the next step.

So the restart loops are gone and the firmware gets as far as its display
set-up; no screen, no scenario yet.

The bring-up aids added on the way (native builds; `super::tap` and
`board.rs`): `WLTEMU_I2C=<bus>[:<hex>],...` prints every address offered on
a bus and answers `<hex>` as a part that takes every byte and reads zero,
printing each transfer; `WLTEMU_SPI` now prints the part's answers too;
`WLTEMU_DSI=1` prints the packets an `orise.otm8009a` panel is sent;
`WLTEMU_UART=<port>` prints what the firmware sends on a character port
(`usart3`); `WLTEMU_STEP` also stops when a fault handler is entered (a fault taken in
the other Security state sets the other bank's `CFSR`) and prints both
banks' `CFSR`, `SFSR` and the stacked frame; `WLTEMU_EXC` adds `CPACR`
(both banks), `NSACR` and both banks' `CFSR`.

### Safe 7: the BLE co-processor (2026-12-13)

**The application is published; the bootloader is not.** Every Safe 7
firmware carries the co-processor's application as an MCUboot image
(`3D B8 F3 96`; 2.13.1 at file offset `0x1D7D1C`, 2.11.1 at `0x1BE888`,
the same size, not the same bytes): header `0x200`, version 1.0.2, image
`0x2A504` bytes, a protected TLV area (`0xA2` = 3, `0xA3` = `T3W1`), then
the SHA-256 (`0x10`) and two 64-byte TLVs (`0xA0`, `0xA1`: signatures
[?]). Its strings: "Trezor BLE Gateway v1.0.2", nRF Connect SDK v2.9.1,
Zephyr v3.7.99, the SoftDevice Controller and MPSL. From the image (read as
data and run): it is linked for **slot 0 at `0xE000`** (73 pointers land on
string starts with that base, at most 36 with another page); its vector
table has 16 + 39 entries and its stack top is `0x20007680`, an
**nRF52832** [?] (PS v1.4); its devicetree names `uart@40002000`,
`spi@40003000`, `gpio@50000000`. Trezor's data repository and the
release assets hold no image of the bootloader (MCUboot, by the SMP it
speaks [?]).

**What runs now** (since round 7, 2026-12-14). The nRF52832 is on the U5's
own board: rsemu's `nrf52832-chip` template (rsemu#252),
`instance ble` in `machines/trezor-t3w1.board`, the two cores taking
turns every 50 µs (`quantum = 50us`, the lockstep the old bridge kept).
Its UARTE0 and the U5's USART3 are the two ends of one `bus::uart` link
(flow control as the link's backpressure), its SPIM0 (`paced`) clocks the
U5's SPI1 as a real slave (`stm32.spi-h7` with `slave = true`, rsemu#251),
and its pins are board wires. Its flash (`src/wallet/trezor/ble.rs`)
holds the carried image in slot 0 and, at 0, **our stand-in for MCUboot's
hand-over**: a few Thumb instructions that sample P0.14 (the strap the U5
drives from PE15 [?]) and, low, set VTOR, the stack and jump to slot 0;
high, wait (a bootloader in serial recovery that answers nothing). The
earlier protocol-level SMP stand-in is gone with the second machine: the
firmware asks for SMP only when the application does not answer, which
it now always does. One stop-gap is left there:

- the application's start-up (Nordic's MDK errata checks, from the image's
  code: `0x34E8A`) reads the Cortex-M4 ROM table's PID0 at `0xF0000FE0`
  unconditionally, not only when FICR's `0x10000130` reads erased (which
  rsemu#252 fixed); the template maps nothing there and the read
  bus-faults into `k_fatal_halt`. `t3w1::nrf_template` adds a 4 KiB `rom`
  page with PID0 = 0x06 to the template's text,
  [rsemu#265](https://github.com/rsemu/rsemu/issues/265).

The rest of the board moved to rsemu's own parts the same day: I2C5/I2C6
are the machine's (rsemu-dev-stm32 0.3, rsemu#247), the panel is rsemu's
`sitronix.st7701s` with 380 columns behind the DSI host (rsemu#248; the
picture is the panel's), the haptic driver `ti.drv2624` on I2C3 (rsemu#249)
and the wireless-power receiver `st.stwlc32` on I2C2 (rsemu#250, no Qi pad
under it: idle, its measurements zero); their interrupt lines are not
identified and stay unwired. With these models and no pairing secret yet,
the 5 s run of 2.13.1 on 2.1.17 ended on the same red screen with the
same hash as before (`12ff843d07f819eb`), in 14 s of host time instead of
22; with the secret provisioned (below) it no longer does, rightly.

**The wiring**, from the firmware (its GPIO set-up and tear-down of PE7,
PE11, PE13, PE15, PG0 beside USART3 and SPI1, from the image's code, and
running it) and from the application (the registers it leaves programmed;
its send path driving P0.29 from its queue, from the image's code):

| U5 | nRF52832 | evidence |
|---|---|---|
| PG0 (out) | nRESET | pulsed low 50 ms when the firmware restarts the part [?] |
| PE15 (out) | strap; P0.14 [?] | high across that pulse when the firmware then speaks SMP: the bootloader's entry [?]; the application senses P0.14 high (`PIN_CNF` SENSE) |
| PE13 (out) | P0.12 | a pulse on it and the application clocks one SPI transfer (GPIOTE channel 7, rising): established by running |
| PE11 (in, EXTI rising) | P0.29 | [?] the firmware reads PE11 before it starts a receive; the application raises P0.29 with frames to send |
| PE7 (in) | P0.25 | [?] the pair left |
| USART3 (1 Mbaud, RTS/CTS) | UARTE0 (TXD P0.06, RTS P0.07, CTS P0.08, RXD P0.09) | both at 1 Mbaud with flow control; used by the bootloader's SMP. The application leaves its UARTE disabled (Zephyr's power management) |
| SPI1 slave (`TSIZE` 254, DMA both ways) | SPIM0 master (SCK P0.03, MOSI P0.01, MISO P0.02, CS P0.00 [?]) | 254-byte frames both ways |

**The SPI protocol**, as it runs (black-box, both sides): every transfer
is a 254-byte frame each way: `0xA0 | channel`, a length, the payload,
zeros, and at byte 253 a CRC-8 (polynomial 0x07) over the first 253 (from
the application's receive path: it checks the CRC and `byte0 & 0xF0 ==
0xA0`, then queues the payload to the channel's thread; an idle side sends
`FF`s). Seen so far: the firmware sends `A2 01 01` (channel 2: the
application answers `A2 29` with its version `00 01 00 02` and the image's
SHA-256), `A1 01 00` (channel 1, command 0: the application answers `A1
1C`, 28 bytes of state), `A1 02 0A 01` (command 0x0A: the application
stores the byte in a flag) and `A1 02 0F 64`; the application acknowledges
each channel-1 command with `A1 01 02` (from its code: every case of its
command switch ends there).

**Where it stops now: the firmware reboots.** With the application up from
power-on, the firmware no longer goes to the bootloader at 1.7 s: it
pulses PE13, reads the application's state, info and version, sends `0A
01` (repeated every 20 ms until the state's byte 5 reads 1, about 110 ms)
and `0F 64`. About 0.4 s later **the whole MCU restarts**, and the same
again after each start (LTDC off, every GPIO back to reset, the boot
sequence from the top: the "exchange every ~0.9 s" is the reboot loop):

- on bootloader 2.1.16, the Non-secure firmware asks its secure monitor to
  reboot (the monitor's SVC dispatcher, call 4, `0x0C05F0CC`, to its
  reboot routine `0x0C073098`), which leaves boot command `0xA5C3D4E2`
  with no argument at `0x30000000` (from the image's code: the third of the
  monitor's and bootloader 2.1.16's reboot routines, beside `0x2_4EEE8828`
  and the error record `0x7CD945A0`); the bootloader takes it and starts
  the firmware again 0.7 s later. What the Non-secure side (its Rust and
  Python layers) failed on before asking is not established;
- by direct boot the firmware stops on its own fatal error, "Invalid
  current bootloader header" (`boot_image.c`, the record `0x7CD945A0`):
  it checks the bootloader it would install, and there is none.

The radio is never started (`RADIO` stays disabled).

**On the bootloader the release carries: the first screen.** 2.13.1
carries 2.1.17 as it is (a `TRZQ` image at `0x2024E4`, not compressed;
`t3w1::carried_bootloader`), and `bootloader auto` now takes it, as it
makes the Safe 5's unpublished ones (`TREZOR_DERIVED_BOOTLOADERS`, kept in
the firmware cache's `derived/`, never in the repository). On it the
firmware stops on a fatal error of its own, **"Bluetooth authentication
failed"** (the error record at `0x30000000`, 2.4 s in), and so does 2.11.1
on its 2.1.16 (2.3 s). The bootloader then draws its red error screen, the
first picture the emulated Safe 7 shows: "Failure / Internal error / IA @
0x0C0337B8 / Please visit trezor.io/rsod / Wait for Trezor restart"
(2.13.1 on 2.1.17, 3 s in). 0x0C0337B8 is its idle loop; "IA" with
GTZC1_TZIC_SR3 bit 24 set suggests a TrustZone illegal-access interrupt
[?] taken there, which part raised it is not established. USB stays off.

The authentication, as it runs (2.13.1 on 2.1.17, 2.33 s): the firmware
sends `A2 21 06` and 32 random bytes (channel 2, command 6: a challenge);
the application answers `A2 41 01` and 64 bytes (a status byte and a
64-byte response: a signature or a MAC over the challenge [?]); 0.1 s
later the firmware gives up with "Bluetooth authentication failed". So the
two next steps: the authentication (the application's strings name
`prodtest/pairing_secret`, a secret provisioned at the factory into both
sides [?]: the application keeps it in its Zephyr settings, the firmware
somewhere of its own (the U5's secret area at `0x0C000000` is left erased
here); the emulator would mint one per device and put it where each side
keeps it, once those places and the response's construction are known), and what raises the illegal
access under bootloader 2.1.17. Run 2026-12-13 on 2.13.1 (bootloaders
2.1.17 and 2.1.16, and direct boot) and 2.11.1 (2.1.16). After the move to the rsemu 0.2 crates (`rsemu-dev-nrf52` for the nRF52832) the same: the 5 s run ends on the same screen (hash `12ff843d07f819eb`). Next: what the
Non-secure firmware requests the reboot for (single-stepping from the
monitor's SVC back into the Non-secure caller; its BLE driver is around
`0x080A0B00`-`0x080A1A00`, its "BLE command failed" errors around
`0x080F76AC`-`0x080F7DC0`, from the image's code).

Bring-up knobs: `WLTEMU_BLE=1` adds the BLE core's PC, LR, SP, r0,
whether it sleeps and its `OUT`/`IN` pins to the diagnostics line;
`WLTEMU_BLE_PEEK=<hex>,...` words of its map (`ble.mem`);
`WLTEMU_SPI=ble-spi` prints each frame the part answers on SPI1.

#### Where each side keeps the secret, and the answer's shape (2026-12-13, round 6)

(Round 7 corrected the U5's half: the backup registers are loaded by the
bootloader from the flash secret area at each start; *Safe 7: the pairing
secret*, below.)

Read black-box from the published images' machine code (marked "from the
image's code"; the Trezor source is GPL-3.0 and is **not** read). The whole
exchange is a **challenge / HMAC-response over a shared 32-byte secret** —
which means the emulator does not need to model the algorithm at all: with
the *same* secret provisioned on both sides, each side's own real code
produces and checks a matching answer. What was established:

- **The U5 keeps its copy in the TAMP backup registers, not at
  `0x0C000000`.** The Non-secure firmware's kernel syscall that drives the
  exchange (`0x080A1678`, reached by SVC 0x67) mints a 32-byte challenge
  with the RNG, sends it as channel 2 / command 6 (`A2 21 06`), reads the
  64-byte answer, and hands challenge and answer to the secure monitor as
  **secure smcall 18** (`0x0C05F130` → `0x0C05FC48` → the verifier
  `0x0C064990`). The verifier derives a key from the stored secret
  (`0x0C0646E0`, an HMAC-based KDF) and checks the answer's first 32 bytes
  (a 32-byte compare loop at `0x0C064A18`). The secret itself is read by
  `0x0C0645CC`, which addresses **`0x56007D00 + index*4`** — the Secure
  alias of the U5's TAMP block (`0x46007C00`, RM0456 Rev 7 §64; backup
  registers `TAMP_BKPxR` at `+0x100`). The store is a packed record table:
  `0x0C064578` skips **8 reserved words** (the BHK, `BKP0R`–`BKP7R`) and
  then each prior record's length; the pairing secret is **slot 1, 32
  bytes** (the KDF calls `0x0C0645CC(1, …, 32)`). The three slots are 32
  bytes each (`BKP8R`–`BKP15R`, `16R`–`23R`, `24R`–`31R`: exactly the U5's
  32 backup registers), and `0x0C0645CC`'s record transform (`0x0C064BE8`)
  **decrypts them with the secure AES engine under a hardware key** (it
  programs the engine at `0x520C0C00`, KMOD/KEYSEL picked per slot): the
  secret is stored hardware-wrapped, not in the clear. All from the image's
  code. In the emulator the backup registers come up erased, so the store
  is empty and the verify fails no matter what the nRF sends — this is the
  "Bluetooth authentication failed". (Whether a real stage loads `BKPxR`
  from the persistent secret area at `0x0C000000`, or the factory writes
  them directly, is not yet established [?].)

- **The nRF keeps its copy in Zephyr settings (`prodtest/pairing_secret`).**
  The channel-2/command-6 handler (`0x0001E8EC` in the application) loads
  the `prodtest` settings subtree (`settings_load_subtree`, the string at
  `0x000372A7`) and reads a 32-byte value, then builds the answer with
  **HMAC-SHA-256** (the ipad/opad `0x36`/`0x5C` block-64 set-up at
  `0x0001F190`, the SHA-256 compression with its round constants at
  `0x0001F254`; the response assembler `0x0001F200` takes a 32-byte key).
  All from the image's code. Zephyr settings live in an NVS partition in
  the nRF's internal flash, which comes up erased here, so the application
  answers from an empty/default secret — a mismatch even if the U5 had one.

- **The answer is 64 bytes but only the first 32 are checked** by the U5
  (the compare is 32 bytes long); HMAC-SHA-256 is 32 bytes, so the first
  half is the MAC over the challenge and the second half is something else
  [?] (a device nonce or public value, not verified here). The status byte
  is `01` (`A2 41 01 …`).

**So provisioning, not algorithm, is the remaining work**: mint one 32-byte
secret per device and write it into the U5's TAMP backup-register record
(slot 1) and into a Zephyr NVS record (`prodtest/pairing_secret`) in the
nRF's flash, the way a factory's prodtest would. The U5 side needs the
secret **wrapped under the emulator's own DHUK** (rsemu's `st.saes` derives
RHUK/DHUK from the board seed deterministically), either by replicating the
wrap or by driving the device's own prodtest; the nRF side needs a valid
Zephyr NVS record. Both storage formats must be reproduced black-box first;
that was not finished this round.

#### "IA @ 0x0C0337B8": the GFXMMU (2026-12-13, round 6)

`GTZC1_TZIC_SR3` is the TZIC's third status register; on the U5G9
(`U5g9Gtzc1`, `GTZC_CFGR3_*_Pos`, RM0456 Rev 7 §5.6.4) **bit 24 of CFGR3/SR3
is the GFXMMU**. So the bootloader's illegal-access handler took a
TrustZone illegal access to the **GFXMMU** while idling at `0x0C0337B8`
after it drew the red error screen through the LTDC — the display scan-out
of the GFXMMU virtual buffer (`0x24000000`) against the TZSC's
`GFXMMUSEC`/`GFXMMUPRIV` gate. Which master's security attribute trips the
gate, and whether rsemu's `st.gtzc`/`st.gfxmmu` over-reports it, is to be
pinned down in a run; the screen is already the device's own RSOD, so the
IA is a late, benign consequence, not the cause of the stop. (Round 7: not so once the authentication passes; the IA then stops the
bootloader after the firmware's first restart, and it is rsemu's LTDC,
rsemu#267: *Safe 7: the pairing secret*.)

**Plain reboot on 2.1.16: not the authentication.** Run with `WLTEMU_BLE=1`
(2.13.1 on bootloader 2.1.16, 3 s, `wltemu run` with `WLTEMU_BOOTLOADER`),
the firmware exchanges version (`A2 01 01` → `A2 29 …`), state (`A1 01
00` → `A1 1C …`), `0A 01` (eight times) and `0F 64`, and asks for the reboot
(boot command `0xA5C3D4E2`) **without ever sending the `A2 21 06`
challenge**. So the reboot comes from a check between `0F 64` and the
authentication, not from it, and the provisioning above would not fix it.
On 2.1.17 the same firmware gets past that point to the challenge. What
differs is the bootloader it runs on. A guess, to be checked: something the
Non-secure side reads from the bootloader, such as its version or its
header against the one it carries, which would be the "Invalid current
bootloader header" seen on direct boot in another form [?]. On the way:
in the authentication's caller, a failed authentication goes to the fatal
error ("Bluetooth authentication failed", `0x080FAC5A` → `0x080FC37C`,
from the image's code).

#### Save states across the two machines (2026-12-14, round 6)

A Safe 7 save state holds both machines: the U5's board section carries
the nRF52's machine, its clock offset, its pending console bytes and the
bridge's pin state. `tests/save_state.rs`
(`a_safe_7_forks_identically_across_both_machines`, run when
`WLTEMU_T3W1_BIN` and `WLTEMU_T3W1_BOOTLOADER` name 2.13.1 and its 2.1.17)
saves at 2.0 s, with the application up, and a fresh wallet loaded with it
goes through the BLE exchange (2.33 s) to the same screen (`12ff843d07f819eb`
at 5 s) and the same diagnostics as the run that went straight through; so
do the scenarios' `state save` / `state` header (13.6 s straight, 7.8 s
resumed). Running it found the bridge saving none of its pin state: a pin
the application held high at the save lost its next falling edge after a
load. Now saved (`trezor.ble` v3, `trezor.ble-pins` v2; older states are
refused). One bit still differs after a load: the nRF52 GPIO's `wired` mask
marks one more pin as driven from outside (the bridge's wire sources keep
no level in the state); the pin reads the same through its pull-down, and
the bridge itself goes when the board takes the `nrf52832-chip` template.

**Round 7: on the crates' releases.** rsemu#247 – #252 are closed;
#247 and #251 shipped in rsemu-dev-stm32 **0.3** (0.3.2; its 0.2.3 has
neither), so wltemu now takes that crate at 0.3.2 (its only other change
to a machine wltemu builds: the H7s' SRAM power-on content became the one
parameter `sram-power-on`, which the Passport's edit now sets). The
two-machine bridge, its pin state and the `wired`-mask bit are gone with
it. A state saved at 2 s and loaded saves the same bytes again, and the
two runs stay byte-identical until the U5 restarts the nRF52 at 2.15 s;
from there rsemu's `nrf.rng` rewinds a loaded stream to seed 0
([rsemu#264](https://github.com/rsemu/rsemu/issues/264): its `load`
keeps the position and not the seed), so the BLE part's random bytes and
what follows them differ, though the screen and the diagnostics at 5 s do
not (`tests/save_state.rs`).

#### Safe 7: the pairing secret (2026-12-14, round 7)

Round 6's reading of where the U5 keeps the secret was half the story.
From bootloader 2.1.17's code (its `secret.c`, by the strings, read as
machine code; the Trezor source is not read): the secret lives in the
**secret area**, the first 8 KiB page of flash (`0x0C000000`), and the
bootloader copies it into the TAMP backup registers at every start:

- the area is valid when its first four bytes read `TRZS` (`0x0C035D10`);
- records 0, 1 and 2 sit at offsets `0x10`, `0x830` and `0x850`, 32 bytes
  each (tables `0x0C04C83C`, `0x0C04C830`); a record is present when its
  bytes are not all `0x00`/`0xFF` (`0x0C035CC8`); the boot hardware key is
  at `0x2000` and is generated there on first boot when absent
  (`0x0C035FEC`), then copied into `BKP0R`-`BKP7R`;
- the bootloader clears the records' backup registers and copies each
  present record into them as it is (`0x0C035F20`): record 1 lands in
  `BKP16R`-`BKP23R`, where the firmware's monitor reads it (round 6).

Writing `BKPxR` directly, as round 6 proposed, is undone by the bootloader
at the next start (seen running: the registers read zero by 1.32 s).

The check itself, from the monitor's code (2.13.1): the record is
decrypted with ST's HAL on the SAES (`0x0C064BE8`): AES-256, ECB, no data
swap, the key the **DHUK** (the first entry of its key-select table
`0x0C08830C`, the one record reads take); the verifier (`0x0C064990`)
derives `K = HMAC-SHA-256(secret, 00 06 00 00 00)` (`0x0C0646E0`, usage 6)
and compares the first 32 bytes of the BLE part's answer with
`HMAC-SHA-256(K, challenge)`. The NS side (`0x080A1678`) sends the
32-byte challenge, waits up to 100 ms for an answer whose first byte is 1
(`0x080A0AD8`) and hands both to the monitor. The application's command 6
(`0x1E9EA`) answers `HMAC-SHA-256` of the challenge under its
`prodtest/pairing_secret` setting **as it is**: so the factory gives the
BLE part `K`, not the secret. Its prodtest channel (channel 3,
`0x1EA94`) stores the 32 bytes it is sent under that name
(`settings_save_one`, `0x1EA5C`).

**What the emulator now does** (`t3w1::pairing_secret`,
`pairing_record`, `ble_pairing_key`; `ble::nvs_sector`), as a factory's
prodtest would:

- mints the unit's secret from the board seed
  (`SHA-256("wltemu trezor-t3w1 BLE pairing secret" ‖ seed)`), never a
  real unit's;
- wraps it for this unit's DHUK, rsemu's `st.saes` derivation (Secure,
  privileged, `KMOD` 0, `KEYSEL` DHUK, ECB, 256 bits, from the board
  seed), each 32-bit word taken most significant byte first as the SAES
  does with no swap (RM0456 §50.4.11), and writes the secret area's header
  and record 1 into the flash image;
- writes `K` into the nRF's settings partition (`0x7A000`, 24 KiB, id 6
  of the application's flash-area table at `0x3685C`) as one Zephyr NVS
  setting: the sector layout is what the application itself writes on an
  erased partition, read back with a debugger read (data up from the
  sector start padded to 4 bytes; 8-byte ATEs down from its end with a
  CRC-8, poly 0x07, init 0xFF, over their first seven bytes; the
  "GC done" ATE before the empty close slot; name count `0x8000`, value
  `0x4000 + id`, name `0x8001 + n`); a test checks it against those bytes.

**Result: the authentication passes.** The application loads `K` (read
back at `0x2000352F`), the backup registers hold the record when the
firmware asks, and 2.13.1 on 2.1.17 goes past "Bluetooth authentication
failed": at 5 s it runs in its Non-secure firmware, no error record.
Only with a stock bootloader: on direct boot nothing copies the record
and the check fails as before.

**Where it stops now: a restart, then the bootloader's IA.** About 7.1 s
in the firmware restarts the MCU plainly (no error record at
`0x30000000`), bootloader 2.1.17 starts again, and about 0.35 s later it
takes a TrustZone illegal-access interrupt in its idle loop and draws
"Failure / Internal error / IA @ 0x0C0337B8": `GTZC1_TZIC_SR3` bit 24,
the GFXMMU. This **is** an rsemu over-report: the bootloader makes the
LTDC (`SECCFGR2` bit 9) and the GFXMMU (`SECCFGR3` bit 24) Secure, but
rsemu's LTDC sends its once-a-frame transfer-error probe (`Ltdc::probe`)
as a Non-secure access whatever the TZSC says, and the probe through the
Secure GFXMMU gate is illegal
([rsemu#267](https://github.com/rsemu/rsemu/issues/267)). A trial
stop-gap, the LTDC on a bus of its own holding only the virtual buffers,
cleared the flag but blanked the picture, so it is not in the board. Round 8
found the restart at 7.1 s: frames broken on SPI1 by the 50 µs lockstep,
not the firmware (*Safe 7: round 8*, below).

#### Safe 7: round 8 (2026-12-14): the restart at 7.1 s, the TROPIC01, the glass, touch

**The restart at 7.1 s was the SPI link, not the firmware.** With
`WLTEMU_SPI=ble-spi` the frames the U5 sent its BLE part came out right for
16 or 17 bytes and then `FF` to the end. In the last one, the CRC byte was
`00` where `CA` belonged. The application drops such frames on their CRC
(round 6). What happened: the nRF52's SPIM0 clocks SPI1 at 8 MHz
(`FREQUENCY` = `0x80000000`, read from the running part), a byte a
microsecond. The U5's SPI1 slave holds 16 bytes in its TX FIFO (RM0456
Rev 7, Table 696), and its GPDMA refills it only while the U5 has its turn.
With the two chips taking turns every 50 µs, the nRF52 clocked up to 50
bytes in one turn, the FIFO underran, and the slave sent its underrun
pattern (rsemu's `stm32.spi-h7`, `UDR`).

The firmware's frames are a CRC-8 over 253 bytes (`0x080A1FE8`, from the
image's code; its send path `0x080A1BB4`, the transfer kick and its 2 s
timeout `0x080A1B04`). After the version exchange it asked for the BLE
part's state (`A1 01 00`) in a frame that arrived broken, so it never got
an answer. For the next 5 s its main loop rebuilt frames that never went
out: every 10 ms sample of the PC was in that CRC loop. At about 7.02 s
its kernel idled (`0x080B4F9C`, `wfi`), and at 7.11 s it entered its
secure monitor and restarted the MCU with no error record. Which check
asks for that restart was not traced, because the cause it waited on is
gone.

The board's `quantum` is now **5 µs**, a third of the FIFO's 16 µs
(machines/trezor-t3w1.board). Every frame now arrives whole:

- the version, the state;
- `0A 01` and `0F 64`;
- the authentication: `A2 21 06` and its 32-byte challenge, answered by
  `A2 41 01`.

Host time barely moves: 2.13.1 for 7.6 s took 42 s at 50 µs, and for 8 s
to its home screen took 45 s at 5 µs. A turn that short also keeps the
1 Mbaud USART link exact, at 10 µs a character. rsemu's `st.gpdma` does
not serve SPI requests on demand as `st.dma` does (the slave asks only
`st.dma`/`st.dmamux` request pins, `spi_h7.rs` `claim_on_demand`). If it
did, the refill would land inside the master's transfer and the quantum
would stop mattering. Not filed: the quantum is the board's to choose.

**Next stop: "Tropic entropy source failed"** (`rng_strong.c`:62, the
monitor's strong RNG, `0x0C064330`, mixing the TROPIC01's random bytes,
`0x0C069CE8`). The TROPIC01 refused every session, because nothing had
paired it with the MCU. From the image's code (2.13.1's secure monitor):

- **The session** (`0x0C068A0C`, pairing slot `n`):
  1. Take the slot's X25519 private key:
     - slot 0: a constant in the image (`0x0C088021`);
     - slot 1: the monitor's KDF (`0x0C0646E0`) over secret-area record 1
       (the BLE pairing secret) with usage 3 (`0x0C0648F8`);
     - slot 2: the same KDF over record 0 with usage 4 (`0x0C064944`).
     Both derived keys are clamped as RFC 7748 §5 says.
  2. Read `ST_PUB` from record 2 (`0x0C0648C4`).
  3. Run the Noise handshake (`0x0C06AB60`).

  The monitor tries slot 2 first, then slot 1 (`0x0C0694E4`).
- **The KDF** is HMAC-SHA-256 keyed with the record, over `00 usage 00 00
  00` (round 7's BLE key is usage 6 of record 1).
- **The secret area's records 0-2** go to `BKP8R`-`BKP31R` as round 7
  found (sizes `0x0C0882D0`, offsets `0x0C0882DC`).

The emulator now pairs them as a factory would (`t3w1::tropic_object`,
`tropic_st_priv`, `tropic_secret`, `tropic_pairing_pub`, `derive`):

- the TROPIC01 gets an `ST_PRIV` minted from the seed (`st-priv`), and the
  public keys of slots 1 and 2 (`pairing-key-1`, `-2`);
- record 2 holds the matching `ST_PUB`, wrapped like record 1;
- slot 0 is left blank. Which slots a shipped part holds, and whether its
  factory key is invalidated, is not established [?].

`pairing-key-1` cannot be written in a machine description: the lexer
stops a name at `-` followed by a digit. The board writes
`pairing-key${"-1"}` ([rsemu#269](https://github.com/rsemu/rsemu/issues/269)).

**STOP-GAP, record 0 withheld
([rsemu#268](https://github.com/rsemu/rsemu/issues/268)).** With record 0
present, the monitor's main (`0x0C05EF64`) treats the unit as provisioned
and does two more things:

1. It resumes a TROPIC01 firmware update (`0x0C069AB4`). That reads
   user-data slot 8 and takes "OK, no data" (libtropic's
   `LT_L3_R_MEM_DATA_READ_SLOT_EMPTY`, decided at `0x0C06C85C`) as
   nothing to resume.
2. It checks the TROPIC01's configuration (`0x0C0696C0`).

rsemu's part answers an erased slot with `FAIL` (DS Rev. A.11 §7.6), so
2.13.1 stopped on "Failed to restore FW update in progress" (`main.c`:134).
Real units boot, so their part answers OK. Without record 0 the monitor
skips both steps and opens its sessions on slot 1. What the configuration
check expects is therefore not exercised yet.

**Result: the home screen.** 2.13.1 on 2.1.17 shows "Trezor / Safe / 7"
at 2.0 s, then its home screen at about 4.7 s: the label "Trezor Safe 7"
alternating with the battery's 100 % in the top bar, and the menu button.
It writes no error record and does not restart (12 s run).

**The glass.** The picture was 50 pixels to the right of where it belongs.
2.13.1 programs the LTDC for 480-pixel lines (`BPCR` = `0x0007001B`,
`AWCR` = `0x01E70223`: the ST7701S's 480 source columns). It draws its
380 pixels as a layer window from column 50 (`L1WHPCR` = `0x01B5003A`).
The panel now drives all 480 columns, and the board shows the middle 380,
the glass (`t3w1::GLASS`, `Board::set_glass`; which 380 columns the module
bonds is [?], and the firmware's window says the middle ones). Every
screen hash changes with this.

**Touch: PC3, not PG15.** Of the EXTI lines 2.13.1 arms (`EXTICR1`-`4`,
`RTSR1` = `0x2808`, `FTSR1` = `0x8020`, `IMR1` = `0xA828`), only PC3 (line
3, rising) has its interrupt enabled in the NVIC (`ISER0` bit 14). EXTI15
never is. With the FT6x06's INT on PC3, a tap is read (the report at
`0x00`) and the device menu opens. In trigger mode, which the firmware
selects, INT pulses low, and the pulse's rising edge is the one it takes.
On PG15 nothing happened.

**USB: not yet ([rsemu#270](https://github.com/rsemu/rsemu/issues/270)).**
At about 4.4 s the firmware brings up OTG_HS with its embedded HS PHY:

- MSP init `0x080A8A8C`: `SYSCFG_OTGHSPHYCR` = `0x2D`, `OTGEN` and
  `OTGHSPHYEN`;
- `USB_CoreInit` `0x080B207C`;
- `USB_DevInit` `0x080B2420`: `GCCFG` bits 24 and 23, the HS core's
  VBUS-valid override.

It never sets `PWRDWN`, the FS PHY's bit. rsemu models the die's USB as
the U585's OTG_FS: it drops those `GCCFG` bits and attaches only on
`PWRDWN`, so the host never sees the device (`usb=detached`). No honest
stop-gap exists: setting `PWRDWN` for the firmware would be a write the
firmware never makes.

**rsemu#267 (the IA screen) is off the normal path.** It shows only if the
firmware restarts into the bootloader. Nothing on the normal path does now.
A stop-gap that keeps the screen drawn was not found: round 7's own bus for
the LTDC blanked it.

**First scenario and matrix.**
`scenarios/trezor-t3w1/first-screen.wlt` covers:

- the welcome screen read;
- the home screen's top bar read ("Trezor Safe 7");
- the menu button tapped, the device menu read ("Pair & Connect /
  Disconnected / Settings / Power"), and closed.

The glyph font `trezor-t3w1.glyphs` (45 glyphs, from these screens) is in
the local glyph repository. `wltemu matrix --versions all --jobs 3`: **13 of 14** releases pass (2.9.3 – 2.13.1, 238 s). 2.9.3 – 2.10.0 run on the bootloaders they carry, 2.1.14 and 2.1.15, which `bootloader auto` now makes as it makes 2.1.17. Borrowing 2.1.16 left them dark: they install their own bootloader at their first start and refused to go below 2.1.16 ("Bootloader downgrade rejected", `boot_image.c`). The one failure is **2.12.1**. Its touch driver reads every report of the tap (down, contact, up, the same bytes 2.12.0 and 2.12.2 take), but its home screen never opens the menu, even after five taps over 6 s. Why: *Safe 7: round 9*, below. Taps are 100 ms: a tap that ends within one report (down then up, no contact) is not taken by 2.12.1, or by any release, as a finger's would be.

Run 2026-12-14 on 2.13.1 and the matrix's releases; the save-state test
(`a_safe_7_forks_identically_across_both_chips`) still passes.

**Left:**

- USB (rsemu#270), and with it every wire-protocol scenario (onboarding,
  restore, signing);
- record 0 and the TROPIC01 FW-update and configuration checks
  (rsemu#268);
- which pairing slots a shipped TROPIC01 holds [?];
- the IA screen if the bootloader ever runs again after the firmware
  (rsemu#267);
- the nRF52 RNG rewinding on load (rsemu#264);
- the ROM table (rsemu#265);
- the radio and NFC.

#### Safe 7: round 9 (2026-12-14): 2.12.1's menu, the label's space

**The label reads "Trezor Safe 7" again.** A learning pass after round 8
had raised the font's `space` from 6 to 7 columns. The screens' own
spacing, measured with `wltemu glyphs show`:

| face | between letters | between words |
| --- | --- | --- |
| the top bar (2.13.1) | at most 3 columns | 6 ("Trezor" to "Safe"), 7 ("Safe" to "7") |
| the large face (welcome, menu) | at most 4 | 10 ("Pair" to "&") |

So `space 6`, the narrowest word gap, which no letter gap reaches. No
`pitch` is needed: every line of these screens has a blank row above and
below it. The font is committed in the glyph repository. The scenario's
label check now wants all of "Trezor Safe 7", and every release of the
matrix breaks out of its loop on it: in the top bar from 2.11.1 on, large
under it in 2.9.3 – 2.11.0.

**2.12.1: the tap reaches the application, which does not open its menu.**
Everything below is from the image's code (2.12.1 and 2.12.2, Non-secure
base `0x0805E000`) and from peeking the running emulator.

- **The touch driver is the same.** The EXTI3 handler (2.12.1
  `0x0809C118`) clears the pending bit and signals the touch event; the
  report is read when the touch source is polled (`0x0809C028`). It reads
  7 bytes from `0x00` and needs `GEST_ID` = 0. `TD_STATUS` = 1 with flag
  `00` gives START, 1 with flag `10` MOVE, and 0 with flag `01` END. While
  a finger is down it reads again after 20 ms with no interrupt. A
  per-task filter (`0x0809C2D8`) passes events on. 2.12.2 has the same
  code, instruction for instruction (`0x0809C83C`, `0x0809C1C0`); only
  the addresses differ.
- **The events arrive.** The application's entry in that filter
  (`0x20265C84` + 16 per task) took START, MOVE and END at 5920, 6000 and
  6080 ms. The press is drawn: the menu button lights up.
- **What the application does next:**
  1. It spends about 150 ms in a timed delay loop (syscall 5 and `wfi`,
     `0x080EB97A`; most likely the backlight fading out [?]).
  2. It redraws the **home screen**, not the menu: DMA2D into the second
     GFXMMU buffer (`0x24400000`), then the LTDC is switched to it. The
     top bar now shows the battery only, and the label stops alternating.
  3. It goes idle in the kernel's event wait (`0x080956FA`, `wfi`),
     waiting on handles `0x3F5` with a deadline about 29 s ahead. 2.12.2
     waits the same way once its menu is up.
  4. Nothing follows within 40 s. 2.12.2, by contrast, draws its menu,
     waits 36 ms and runs a second delay loop (the fade-in [?]).
- **Not the cause** (each one tried, 2.12.1 against 2.12.2):
  - where and how the screen is touched: taps from y = 100 to 515, taps
    of 30 ms to 1.5 s, swipes up and down, a second tap. A tap on the
    upper half brings the label back, so the home screen is still alive;
    the menu button then does the same thing again.
  - VBUS absent (`vbus = false`); a 2 µs lockstep;
  - the BLE part's frames after the tap, byte for byte the same as
    2.12.2's. Every release from 2.12.0 to 2.13.1 carries the same BLE
    image (1.0.2, the same SHA-256).
  - the LTDC and DSI registers, the DMA2D's status (no error flag), the
    PMIC's traffic and its interrupt line (PH13).
- **What 2.12.1 has that neither neighbour has.** Its application names
  `wait_task` and `wait_for_suspend`, which 2.12.0 and 2.12.2 do not, and
  its kernel has 14 event sources where 2.12.2 has 11.
- **Where the stop must be.** The menu's workflow ends, or waits on
  something inside the application, before it draws. The touch
  controller's model and the board wiring are ruled out. The cause is not
  established black-box. No rsemu issue: nothing points at a generic
  part. Whether a real 2.12.1 opens this menu on an unconfigured unit is
  not known [?]. A capture from a real unit would settle it.

The matrix is unchanged by this round: **13 of 14** (`wltemu matrix
--versions all --jobs 3`, 423 s), 2.12.1 the one failure.

#### Safe 7: round 10 (2026-12-14): rsemu's fixes, USB, suspend and wake

All six rsemu issues the Safe 7 waited on are closed. Each fix was
checked against the crate source of the locked release:

| issue | release | what it changed here |
| --- | --- | --- |
| [#265](https://github.com/rsemu/rsemu/issues/265) | rsemu-dev-nrf52 0.2.6 | the `nrf52832-chip` template maps the ROM table at `0xF0000000`. The ROM-table page and its edit to the template are gone; the template is used as it ships |
| [#269](https://github.com/rsemu/rsemu/issues/269) | rsemu-core 0.2.7 | `pairing-key-1` and `pairing-key-2` are written plainly; the `${"-1"}` spelling is gone |
| [#264](https://github.com/rsemu/rsemu/issues/264) | rsemu-dev-nrf52 0.2.6 | the nRF RNG keeps its seed across a load. `a_safe_7_forks_identically_across_both_chips` compares whole states again: a state saved at 2 s and loaded matches the straight run byte for byte at 5 s, through the nRF52's restart (55 s, 2.13.1) |
| [#267](https://github.com/rsemu/rsemu/issues/267) | rsemu-dev-stm32 0.3.3 | the bootloader re-entered after the firmware draws its screens; no "IA" screen (below, *Suspend and wake*) |
| [#270](https://github.com/rsemu/rsemu/issues/270) | rsemu-dev-usb 0.2.4, rsemu-dev-stm32 0.3.3 | the U5G9's OTG_HS with its embedded PHY attaches; nothing to change in the board, whose `usb` bus was already wired |
| [#268](https://github.com/rsemu/rsemu/issues/268) | rsemu-dev-secure 0.2.6 | an empty user-data slot reads OK with no data. The firmware's slot-8 read now passes, but record 0 stays withheld for a new reason ([#272](https://github.com/rsemu/rsemu/issues/272), below) |

**Record 0 tried, and withheld again (rsemu#272).** With record 0 in the
secret area, 2.13.1's monitor treats the unit as provisioned. Two more
things the emulated TROPIC01 needed, from the image's code (2.13.1's
secure monitor):

1. **Its R-Config with `CFG_START_UP[MAINTENANCE_ENA]` (bit 3) clear.**
   - At every start the monitor reads R-Config address 0 (`0x0C069818`,
     `R_Config_Read` built at `0x0C06C3B4`).
   - It takes the bit set as a TROPIC01 firmware update left in progress,
     and tries to resume it (`0x0C069AB4`).
   - It sets the bit itself when it starts an update (`0x0C069B9C`).
   - A part fresh from the fab has every configuration bit set (DS
     §7.2.2). A provisioned unit's part therefore has the bit clear. The
     board now gives the part that R-Config (`t3w1::tropic_r_config`).
     The rest of the configuration the firmware checks against its own
     tables and writes itself (`0x0C0692BC`, 27 words at the addresses of
     the table `0x0C08832A`). What a shipped part holds before that is
     [?].
2. **A CHIP_ID from a batch the firmware knows.**
   - The monitor picks the configuration it expects by the CHIP_ID's
     `BATCH_ID`, bytes 96–100 (`0x0C068E84`).
   - It compares them with four batches (`0x0C088360` in 2.13.1; the
     same table in 2.12.2 – 2.13.1, absent before).
   - rsemu's synthesised CHIP_ID has zeros there.
   - The board now gives the part a CHIP_ID shaped as rsemu's, with the
     table's first batch (`t3w1::tropic_chip_id`; which batch a unit's
     part is from is [?]).

With both, and rsemu#268's fix, 2.13.1 passes the resume check and the
configuration check (`main.c`:134 and :136) and starts its Non-secure
firmware. At about 4.9 s the firmware then calls the monitor's
TROPIC01-update service (`0x0C069B00`; stopped there with
`WLTEMU_STEP_PC`):

1. It sets `MAINTENANCE_ENA` and reboots the part into maintenance mode.
2. "Please wait..." shows on the screen.
3. rsemu's part reports firmware 1.0.0 for both cores, and answers the
   update requests `GEN_ERR`: it has no firmware to update.
4. About 2 s later the MCU restarts with the update marked in progress,
   and the next start stops on "Failed to restore FW update in progress"
   (`main.c`:134).

The image bundles RISC-V and SPECT firmware whose versions are
`00 00 01 02` and `00 00 03 01` in `Get_Info_Req` order (`0x0C0914C0`,
`0x0C08B67C`). Filed as
[rsemu#272](https://github.com/rsemu/rsemu/issues/272): either a
property for the reported versions or a part that takes the update.
Until then record 0 stays withheld (STOP-GAP, `t3w1::flash_image`). The
monitor then skips all of this, as before. The R-Config and CHIP_ID stay
provisioned: they are harmless without record 0, and needed with it.

**USB enumerates, and the Safe 7 speaks only THP.** With rsemu#270 fixed,
every release enumerates (`usb=1209:53c1 configured`) and shows the green
"connected" dot in its top bar. A plain `Initialize` (`?##` framing) is
answered with `Failure` `InvalidProtocol`, on 2.9.3, 2.11.1 and 2.13.1
alike. The Safe 7 speaks only the Trezor Host Protocol (THP): channel
allocation, a Noise handshake and pairing before any message.

wltemu's host does not speak THP. Its specification is in Trezor's
repository and its implementation in trezorlib, both off limits
(CLAUDE.md). It has to be learned black-box, from the image's code and
from the device's answers. None of the Safe 5's wire-protocol scenarios
(onboarding, restore, passphrase, sign-message, sign-tx) can run on the
Safe 7 until then. `first-screen.wlt` now ends by checking the
enumeration and the `InvalidProtocol` answer.

**Suspend and wake.** A press of the power button on the home screen
suspends the device:

- the screen goes dark (PB9, the backlight's enable [?], low);
- the MCU sleeps with its GPIO state kept.

A second press wakes it. The firmware then:

1. pulses the BLE part's reset (PG0, 50 ms);
2. pulses **PD10** low for about 10 ms;
3. restarts the MCU.

Bootloader 2.1.17 runs again and opens the OPTIGA with a fresh link:
frame number 0, no resynchronisation. Before this round, the bootloader
then stopped on "Failure / Internal error / Cannot initialize optiga. /
optiga_init.c:62". That was a missing board wire, not rsemu#267: PD10
went nowhere, so the part kept its old link state.

PD10 is the OPTIGA's reset or supply [?], as PB1 is on the Safe 5:

- the monitor makes it an output at about 1.39 s on the first boot;
- holds it low for 20 ms, then high, before its first OPTIGA transfer;
- PD14 is made an output and held low with it.

It is now wired to the part's `rst` (`machines/trezor-t3w1.board`). With
it, the device wakes through the bootloader, which draws correctly (no
"IA" screen), and returns to its home screen. The new scenario
`suspend.wlt` covers it.

**2.12.1's menu tap**, re-checked on the new crates: it still redraws the
home screen instead of opening the menu. Nothing changed (round 9).

**Glyphs.** The large face's "Failure" and "Wait for Trezor restart", and
"Please visit trezor.io/rsod" from the error screen, learned into
`trezor-t3w1.glyphs` (84 glyphs; local glyph repository). In this face
`I` and `l` are the same bitmap, so "Internal" reads with an `I`.

**Matrix** (`wltemu matrix --versions all --jobs 3`, `first-screen.wlt`
and `suspend.wlt`): `first-screen.wlt` passes on **13 of 14** releases. 2.12.1 is the one failure, as in round 9, and every other release enumerates and answers `InvalidProtocol` (366 s). `suspend.wlt` passes on **14 of 14** (274 s).

**Left:**

- THP, and with it every wire-protocol scenario (done in round 11, below);
- rsemu#272, and with it record 0, the slot-2 session, the TROPIC01
  firmware update and the configuration check on the normal path;
- 2.12.1's menu tap;
- which pairing slots, configuration and firmware a shipped TROPIC01
  holds, and which batch it is from [?];
- the radio and NFC.

#### Safe 7: THP, the host side (2026-12-15, round 11)

wltemu's host now speaks the Trezor Host Protocol (`wltemu::drive::trezor::thp`,
behind the `trezor` feature; the scenario steps `trezor start thp`,
`trezor code` and `trezor session`, docs/automation.md). It was learned
black-box: Trezor's specification, trezorlib and Suite were not read. The
sources:

- **The image's code.** Releases 2.9.3 – 2.12.5 implement THP in frozen
  MicroPython (`trezor/wire/thp/*.py`, `apps/thp/*.py`, qstrs in 2.11.1's
  frozen-module pool); 2.13.x moved it to Rust (`rust/src/thp/`). The
  bytecode of 2.11.1 was disassembled with MicroPython's own MIT-licensed
  bytecode format (`tools/trezor-schema/mpydis.py`: the frozen module's
  raw code, its prelude and opcodes; `python3 -I mpydis.py
  trezor-t3w1-2.11.1.bin 0x0805E000 trezor/wire/thp/crypto.py`). Everything below marked "image" comes from it.
- **The message definitions** of 2.13.1's Rust tables (field numbers and
  types, `tools/trezor-schema`'s reader): `ThpCreateNewSession` (1000)
  `{passphrase 1, on_device 2, derive_cardano 3}`, `ThpPairingRequest`
  (1008) `{host_name 1, app_name 2}`, `ThpPairingRequestApproved` (1009),
  `ThpSelectMethod` (1010) `{selected_pairing_method 1}`,
  `ThpPairingPreparationsFinished` (1011), `ThpCredentialRequest` (1016)
  `{host_static_public_key 1, autoconnect 2, credential 3}`,
  `ThpCredentialResponse` (1017) `{trezor_static_public_key 1, credential
  2}`, `ThpEndRequest`/`ThpEndResponse` (1018/1019), the code-entry
  messages 1024 – 1028 (`commitment`, `challenge`,
  `cpace_trezor_public_key`, `cpace_host_public_key` + `tag`, `secret`),
  QR code 1032/1033, NFC 1040/1041; `ThpDeviceProperties` `{internal_model
  1, model_variant 2, protocol_version_major 3, protocol_version_minor 4,
  pairing_methods 5 (repeated)}`; `ThpHandshakeCompletionReqNoisePayload`
  `{host_pairing_credential 1}`. `ThpPairingMethod`: 1 skip, 2 code entry,
  3 QR code, 4 NFC (the frozen enum module).
- **The running firmware's answers**, which confirmed each layer as it was
  written: every release allocates a channel, completes the handshake,
  pairs and answers on the encrypted channel.

Public standards used: The Noise Protocol Framework (rev. 34), RFC 7748
(X25519), NIST SP 800-38D (AES-GCM), RFC 2104 (HMAC), FIPS 180-4, RFC 9380
§6.7.1 (Elligator 2) and the CPace draft's generator string.

**Framing** (image: `trezor/wire/thp/__init__.py`, `control_byte.py`,
`checksum.py`, `channel.py`, `interface_context.py`):

- 64-byte packets. An initiation packet: `ctrl` (u8), channel id (u16
  BE), length (u16 BE, the payload and the CRC), payload, CRC-32 (the
  zlib/ISO 3309 one, `trezor.crypto.crc.crc32` chained over header then
  payload, big-endian). A continuation packet: `0x80`, the channel id, the
  next 61 bytes.
- `ctrl`: `0x00`/`0x01` handshake init request/response, `0x02`/`0x03`
  completion request/response, `0x04` encrypted transport, `0x20` ACK,
  `0x40`/`0x41` channel allocation request/response, `0x42` error,
  `0x43`/`0x44` ping/pong, `0x80` continuation. Bit 4 (`0x10`) is the
  sequence bit, bit 3 (`0x08`) the ACK bit; the message kind is `ctrl &
  0xE7`.
- A `?` (`0x3F`, the old framing) is answered with the fixed report
  `?## 00 03 00000002 08 11`: `Failure` code 17, `InvalidProtocol`.
- Channel allocation on the broadcast channel `0xFFFF`: an 8-byte nonce;
  the answer is the nonce, the new channel id (2 bytes) and the encoded
  `ThpDeviceProperties`. Ping echoes its 8 bytes as a pong.
- Alternating-bit protocol: every handshake and transport message carries
  the sender's sequence bit and is acknowledged by an ACK whose ACK bit is
  that sequence bit; the sender waits for it (the device retransmits up to
  50 times, its delay growing, then gives up with "THP retransmission
  timeout"); a message with the sequence bit already seen is acknowledged
  again and dropped.
- Errors (`0x42`, one byte): 1 transport busy, 2 unallocated channel, 3
  decryption failed, 5 device locked.

**Handshake** (image: `crypto.py`, `received_message_handler.py`):
`Noise_XX_25519_AESGCM_SHA256`, the host the initiator.

1. The host sends its ephemeral key and one byte (bit 0: "try to unlock",
   the device then asks for its PIN); exactly 33 bytes.
   `h = SHA-256(protocol name ‖ ThpDeviceProperties)` (the properties are
   the prologue), then MixHash of the key and of the byte.
2. The device answers its ephemeral key, its static key *masked* and
   sealed, and an empty payload sealed (32 + 48 + 16 bytes). The mask: it
   sends `X25519(SHA-256(s ‖ e), s)` instead of `s`, and mixes
   `X25519(SHA-256(s ‖ e), DH(s, e_host))` for `es`, so the host's DH
   with the masked key agrees. Its static key is derived from the
   device secret (`bip32.from_seed(device_secret, "curve25519")`, path
   `m/(0x80000000 | "\0THP")`): per device, minted by the firmware, nothing
   for wltemu to provision.
3. The host sends its static key sealed (nonce 1) and the
   `ThpHandshakeCompletionReqNoisePayload` sealed (nonce 0 under the next
   key): its pairing credential when it has one.
4. The split gives (host to device, device to host). The device answers
   one byte sealed with its sending key, nonce 0: 0 unpaired, 1 paired, 2
   paired with autoconnect. Each direction's transport nonce counts from
   0; the device's first is therefore 1.

AES-GCM's IV is four zero bytes and the nonce (u64 BE). A transport
payload decrypts to the session id (u8), the message type (u16 BE) and the
protobuf message. The final handshake hash is what pairing binds to.

**Sessions** (image: `received_message_handler.py`, `apps/base.py`):
session 0 is seedless (any session id the device does not know becomes a
seedless one). `ThpCreateNewSession`, sent on the new session's id (1 –
255), derives the seed (with its passphrase, or on the device) and answers
`Success` "New session created."; a device with no seed answers `Failure
NotInitialized`.

**Pairing** (image: `apps/thp/pairing.py`, `cpace.py`; every release
offers code entry only: `pairing_methods: [2]`):

1. `ThpPairingRequest` with a host and app name: the device asks "Allow
   <app> on <host> to pair with this Trezor?" (Confirm), then answers
   `ThpPairingRequestApproved`.
2. `ThpSelectMethod` (2, code entry): the device draws a 16-byte secret
   and sends `ThpCodeEntryCommitment` = SHA-256(secret); the host answers
   `ThpCodeEntryChallenge` (32 bytes); the code is
   `SHA-256(0x02 ‖ h ‖ secret ‖ challenge)` as a big-endian integer modulo
   10⁶, shown on the screen ("One more step / Enter this one-time security
   code on <host>"), and the device sends its CPace key,
   `ThpCodeEntryCpaceTrezor`.
3. CPace: the generator is Elligator 2 (RFC 9380, Curve25519) of the first
   32 bytes of SHA-512(`08 "CPace255"`, `06` code, `6F` 111 zero bytes,
   `20` h, `00`); the host's key on it, and the tag SHA-256 of the shared
   point, in `ThpCodeEntryCpaceHostTag`. The device checks the tag and
   reveals its secret (`ThpCodeEntrySecret`); the host checks the secret
   opens the commitment and gives the code typed (`verified=true` in the
   log).
4. `ThpCredentialRequest` (the host's static key) → `ThpCredentialResponse`
   (the device's static key and a credential for the next connection),
   `ThpEndRequest` → `ThpEndResponse`: the channel takes every message.

**A locked device** (round 12; image: `received_message_handler.py`
`_check_unlocked`, run after the init request and again after the
completion request): with "try to unlock" clear it answers error 5,
device locked; with it set it brings up its PIN entry ("Enter PIN", the
tries left, a keypad shuffled each time) and the handshake goes on once
the PIN is entered (`unlock.wlt`, `trezor start thp unlock`).

**Connecting again** (round 12; image: `apps/thp/credential_manager.py`,
`received_message_handler.py` `_handle_state_handshake`, `apps/thp/pairing.py`
`handle_credential_phase` and `_handle_credential_request`,
`trezor/wire/thp/channel.py` `is_channel_to_replace`, `trezor/wire/thp/ui.py`;
confirmed on 2.9.3 and 2.13.1 by `reconnect.wlt`):

- The credential is opaque to the host: the encoded `ThpPairingCredential`
  `{cred_metadata 1: ThpCredentialMetadata {host_name 1, autoconnect 2,
  app_name 3}, mac 2}`, the MAC an HMAC-SHA-256 of the encoded
  `ThpAuthenticatedCredentialData {host_static_public_key, cred_metadata}`
  under a key the device derives from its device secret (SLIP-21 path
  `"TREZOR"`, `"THP credential authentication key"`, a counter it keeps in
  storage and raises to invalidate them all). It outlives a power cycle.
  The host keeps it with the device's static key from the same
  `ThpCredentialResponse`.
- At the next connection the host presents it as
  `host_pairing_credential` in the completion request's noise payload,
  with the same static key. The device answers 1 (paired) when it checks,
  or 2 (paired, autoconnect) when it also still holds an open channel
  for that host key (a host application started again, same boot); the
  channel then skips pairing (state TC1): only `ThpCredentialRequest` and
  `ThpEndRequest` are taken. An invalid credential is ignored (0, pairing
  as usual).
- The first of those messages brings up "Connection dialog / Allow <app>
  on <host> to connect with this Trezor?" (Confirm), unless the
  credential carries autoconnect or the state was 2.
- `ThpCredentialRequest autoconnect=true` is refused during the first
  pairing ("Cannot ask for autoconnect credential after pairing"); on a
  connection made with a valid credential it asks "Autoconnect credential
  / Allow <app> on <host> to connect automatically to this Trezor?"
  (Confirm) and issues one with `autoconnect` set; with it, a later
  connection goes through without a question.
- The device's static key travels masked; a host that has it checks the
  mask (`X25519(SHA-256(s ‖ e), s)` with the device's ephemeral key `e`)
  and so knows it is talking to the device that issued the credential.
  wltemu does, and reports it as `trezor_static=true`.

**Busy and retransmission** (image: `interface_context.py` `handle_packet`,
`channel.py` `_get_reassembled_message` and `write_encrypted_payload`,
`trezor/wire/__init__.py`'s buffer provider): the device holds one pair of
message buffers, so it serves one channel at a time. A packet for another
allocated channel is answered with error 1, "transport busy", and the
channel being served gives way when its last write is over a second old.
So a host that connects again in the same boot may see its first message
answered "busy" (2.13.1 answers the first transport message so; 2.9.3
took it at once) and sends it again: wltemu waits a second and does, up to 20 times
(`ThpTransportBusy` in the log). A lost ACK makes the device send its
message again (up to 50 times, the delay growing); the host acknowledges
the copy again and drops it. A host message whose ACK did not come goes
again after a second, and the device acknowledges and drops the copy.
`trezor drop host-ack|device-ack N` loses ACKs on purpose; the unit tests
in `thp.rs` run each path against a model of the device's side, and
`retransmit.wlt` against the firmware.

The host's randomness (keys, nonces, challenge) and its static key come
from a fixed seed, so runs are deterministic; the device's code still
differs per release and seed (its RNG), and is read off the screen as a
user would. Not done: QR and NFC pairing (no release offers them over
USB), and BLE.

**Which models speak THP.** Only the Safe 7. No Safe 3 (rev. A or B) or
Safe 5 release image carries THP code (no `trezor/wire/thp` module, no
`rust/src/thp`, no `Noise_XX_25519_AESGCM_SHA256`; checked on every cached
T2B1, T3B1 and T3T1 image, 2.6.3 – 2.13.1), and their scenarios keep the
`?##` framing.

**Scenarios** (`scenarios/trezor-t3w1/`): `pair.wlt`, and the five the
Safe 5 has, each pairing first (`pair.inc`): `onboarding.wlt`,
`restore.wlt` (`recover-abandon.inc`), `passphrase.wlt`,
`sign-message.wlt`, `sign-btc.wlt`; and THP's own: `reconnect.wlt` (the
credential, autoconnect), `retransmit.wlt` (lost ACKs both ways) and
`unlock.wlt` (a PIN-protected device unlocked in the handshake). What the
Safe 7's screens need:

- the pairing dialog's Confirm and the code's six digits, read in the
  light face of the word pages;
- the restore's multi-tap keyboard (abc/def/ghi at 67, 190, 312 by 148,
  250, 352): four letters, the check mark (312, 453) completes the word
  in green, a tap on it (190, 52) takes it; the word asked for read off
  the screen ("Word N", 260 25 120 25);
- the PIN keypad: the same nine places and (190, 453), its digits
  shuffled each time and read off the screen (`pin.inc`), the check mark
  at (312, 453);
- the backup's words one to a page, the down arrow (273, 475) to the next;
  the check's "Select word N from your wallet backup" ("#N" on the
  older releases, 2.9.3 – 2.12.0 at least) among three answers;
- the passphrase given with the session, `ThpCreateNewSession
  passphrase=TREZOR`: the device says "The next screen shows your
  passphrase.", shows it, and takes it with "Confirm passphrase";
- SignMessage: "Signing address" (Continue), "Confirm message" (held);
  SignTx: "Recipient #1" (Continue), its amount (Confirm), the total and
  fee (held to sign).

**Matrix** (`wltemu matrix --versions all --jobs 3`, all eight Safe 7
scenarios, 2026-12-15): **100 of 112** in one run (4687 s). The eleven
onboarding failures were glyphs: the check's numbers in its bold face
(learned: 6 and 12; the matrix reads the font once, at its start) and an
`i`'s dot read as a line of its own over "surprise" (`tap-match` now drops
a line of only unknown glyphs). Re-run with those: onboarding 10 of 10
(864 s) and 2.9.3's by `wltemu script` from the same prefix state. So
every scenario passes on all 14 releases (2.9.3 – 2.13.1) but
`first-screen.wlt` on 2.12.1 (its menu tap, round 9): **111 of 112**.

Round 12 (2026-12-15, `--versions all --jobs 3`, the eleven Safe 7
scenarios with `reconnect.wlt`, `retransmit.wlt` and `unlock.wlt`):
**153 of 154** in one run (7296 s): the three new scenarios pass on all 14
releases (2.9.3 – 2.13.1), and so do the eight earlier ones, restore now
reading "Word N" off the screen; the one failure is again `first-screen.wlt`
on 2.12.1 (its menu tap, round 9).

Glyphs learned into `trezor-t3w1.glyphs` (local glyph repository): the
pairing dialog and code screen, the recovery and onboarding screens, the
word pages, the backup check's two faces, the passphrase, message and
transaction screens, the PIN entry and THP's connection dialogs, and the
monospace faces of addresses and amounts. Round 12 completed the word
pages' lower case (f, j, q, v, w, x, z) with a backup chosen for them:
`ResetDevice entropy_check=true` reveals a round's internal entropy in the
next round's `EntropyRequest` (`prev_entropy`, committed to as
HMAC-SHA-256(entropy, "") in the round before), and the secret is
SHA-256(internal ‖ host entropy) cut to the strength (image:
`apps/management/reset_device/__init__.py`, `_compute_secret_from_entropy`;
the commitment checked). The emulator's RNG being deterministic, a second
run takes the same internal entropy, and a host entropy found offline gave
"foot just frozen cancel wisdom pumpkin explain office avoid drip fit
equal". The restore's "Word N" digits are all learned (restore reads N
off the screen), the check's bold digits 0 – 9 (onboarding run with
machine seeds 2 – 16 until each had been asked), and its answers' face
(n, v, w, and j, q, x from the chosen backup's check).

The web page's Trezor panel speaks THP too (round 12): a THP switch, on
for the Safe 7, "unlock", the pairing messages, the code read off the
screen, the credential (with autoconnect), the end of pairing, a new
session and "reconnect" (`trezorStart {thp, unlock, reconnect}`,
`trezorCode`; web/e2e "the THP controls").

**Left:** QR and NFC pairing (no release offers them on USB); THP over BLE
(the radio is not modelled).

## Wire protocol

wltemu speaks the Trezor wire protocol itself (`wltemu::drive::trezor`,
the `trezor` scenario steps in docs/automation.md); no host tool is needed.
The schema, every message type, field and enum, is learned black-box from
the published Model T 2.13.1 image by `tools/trezor-schema/extract.py`
(layout and evidence: `tools/trezor-schema/FORMAT.md`), and turned into
`src/drive/trezor/schema.rs` by `gen.py`:

```sh
python3 -I tools/trezor-schema/extract.py trezor-t2t1-2.13.1.bin /tmp/s.json
python3 -I tools/trezor-schema/gen.py /tmp/s.json > src/drive/trezor/schema.rs
```

412 messages (274 with wire ids), 1403 fields, 60 enums. The wire ids match
live traffic; tags and types agree with the Model One 1.14.3 image's nanopb
tables wherever both define a field (`t1check.py`). Notes:

- `TxAck` (wire 22) has no definition of its own: `TxAckInput`,
  `TxAckOutput`, `TxAckPrevMeta`, `TxAckPrevInput`, `TxAckPrevOutput` and
  `TxAckPrevExtraData` all travel as 22, and the device reads whichever it
  asked for.
- A few fields exist only in the Model One image (Initialize 2, ResetDevice
  5, SignTx 7, Features 17, ApplySettings 1 and 5, RecoveryDevice 4); their
  names are not in it (nanopb keeps none), so they decode as `#n`.
- `sint32` as zig-zag is inferred by symmetry with `sint64` (Stellar amounts
  on the Model One confirm the latter).
- The extractor finds the frozen enum modules by name only in 2.13.1 so far.

