# Specter DIY

Crypto Advance's do-it-yourself wallet: an ST **STM32F469I-DISCO** board
(ST UM1932) running Specter's MicroPython firmware (MIT,
`cryptoadvance/specter-diy`), with a GM65-class (Waveshare) QR scanner on the
Arduino header. The firmware is run, not read: what is below is from the
published images run black-box, Specter's own `docs/` (assembly,
communication, security model), UM1932 and the part datasheets.

## Status

| what | state | verified by |
|---|---|---|
| boot chain | the published `initial_firmware_v1.10.5.bin` runs its start-up code and bootloader; first boot sets RDP level 1 and asks for a power cycle ("Read protection is now: Level 1 / Press power button to reboot"), as on the device; after `replug` the bootloader verifies and starts the main firmware (VTOR `0x08020000`); the firmware's own reboot (`NVIC_SystemReset`) goes through the same chain | `scenarios/specter-diy/boot.wlt`, `restore.wlt`; `tests/specter.rs` |
| onboarding | "Generate new key": the twelve words read off the screen (glyph font), a valid BIP-39 mnemonic whose fingerprint, m/84h/0h/0h xpub and first address are the device's (over USB); "Show recovery phrase" after the PIN again, the words and the "Plaintext" QR code read off the screen derive the same fingerprint | `scenarios/specter-diy/onboarding.wlt` |
| passphrase | Settings, "Enter passphrase", TREZOR typed (shift, letters), Done: fingerprint `b4e3f5ed`, the xpub and `bc1qv5rmq0kt9yz3pm36wvzct7p3x6mtgehjul0feu` checked against BIP-39's seed for the passphrase | `passphrase.wlt` |
| wallet | "abandon x11 about" restored: master fingerprint `73c5da0a`, the m/84h/0h/0h xpub and the first receive address `bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu`, each checked against outscript; a PSBT signed through the scanner, the signed PSBT read off the screen and its transaction verified under Bitcoin Core's script rules | `restore.wlt` |
| main firmware | runs (MicroPython), formats its internal flash file system on first start, then LVGL draws | see *Boot timeline* |
| display | DSI → OTM8009A, LTDC + DMA2D: the bootloader's screens render exactly | PNGs of the scenario |
| touch | FT6x06 on I2C1 (rsemu's), `InputEvent::Touch`: the scrambled PIN keypad read and typed (`tap-match`), the PIN set (choose, confirm), the main menu, "Enter recovery phrase" and its QWERTY keyboard (twelve words typed key by key, Next word, Done), Device settings and its menus, the transaction review | `scenarios/specter-diy/restore.wlt` |
| QSPI NOR (`/qspi`) | the firmware formats, mounts and keeps its wallets and settings there (FAT on the N25Q128A, rsemu 0.0.28's `flash.spinor` with `family = "n25q"`): the default wallet after a key is loaded, the USB setting kept across the reboot | `restore.wlt` (fixed upstream: [rsemu#183](https://github.com/rsemu/rsemu/issues/183)) |
| QR scanner | rsemu's `grow.gm65` on USART6, codes from `Wallet::show_code` / the `qr` scenario step; main menu *Scan QR code* reads a PSBT (Base64) at once, shows the transaction, and on *Confirm* shows the signed PSBT as a QR code, which `capture NAME qr` reads back off the screen | `restore.wlt` |
| USB | OTG FS on bus `usb`, the host on the CDC data interface. The firmware leaves USB off (`pyb.usb_mode(None)` at boot) until *Device settings → Communication → USB communication* is switched on and the device rebooted; it then serves its text protocol only with VBUS high on PA9 and once the host has opened the port (DTR/RTS: `SET_CONTROL_LINE_STATE`, which the board's host sends after configuring the device, as a PC's serial driver does). `fingerprint`, `xpub`, `showaddr` answered (`usb line`, `capture NAME usb`) | `restore.wlt` |
| save states | the machine (touch contacts and the scanner's queued codes are device state in it) and the USB host; saved, loaded and run on, bit for bit the straight run | `tests/save_state.rs` (synthetic, and the published image with `WLTEMU_SPECTER_BIN`) |
| microSD | the SDIO socket with `sd.card`, 32 MiB, empty at power-on; `Wallet::insert_card`/`card`/`eject_card` (scenario `card` steps); its detect switch on PG2 (UM1932 Rev 5 §4.8), high while empty | `tests/specter.rs` (in, out, power cycle, save state) |
| Specter Shield, Shield Lite | `specter-shield`, `specter-shield-lite`: the same board with the Shield's smartcard slot (*Specter Shield*, below). With a card in, the firmware keeps its PIN and key on it: the card's ATR, T=1, the MemoryCard applet's secure channel, the PIN set on the card, the key saved to it encrypted and loaded back after a power cycle; the card pulled out and pushed back in (`Wallet::smartcard`) | `scenarios/specter-diy/smartcard.wlt`; unit tests of `src/wallet/specter/smartcard.rs` (Specter's host side of the channel played against the card; T=1 framing; a card pulled and pushed back); `tests/specter.rs` |

## Firmware

GitHub releases of `cryptoadvance/specter-diy` (catalog source `Specter`,
prefix `initial_firmware_`): from v1.4.0, `initial_firmware_vX.bin` (the
whole flash from `0x08000000`, 1 966 048 bytes), `specter_upgrade_vX.bin`
(an SD-card upgrade for a device that already has the bootloader) and a
PGP-signed `sha256.signed.txt`. Before v1.4.0, `specter-diy.bin` (no
bootloader; not supported here). Every asset is checked against the GitHub
API's SHA-256 digest (docs/firmware.md).

Layout of `initial_firmware_v1.10.5.bin` (black-box, from its contents):

| flash | what |
|---|---|
| `0x08000000`, < 16 KiB | start-up code: vector table (stack `0x20050000`, reset `0x0800063d`) |
| `0x08020000` – `0x08174000` | the main firmware (vector table at `0x08020000`) |
| `0x081C0000` – `0x081D8000` | the bootloader, linked to run at `0x0` (its vector table holds `0x0001xxxx` handlers): the start-up code copies it to SRAM and remaps SRAM to `0x0` |
| `0x081DC000` – `0x081E0000` | integrity-check records (`INTG` at the end) |

## Boot timeline (v1.10.5, rsemu 0.0.30, interpreter)

| virtual time | what |
|---|---|
| 0 – 0.2 s | start-up code, bootloader: clocks, the LCD (a DSI read of the panel's DDB, `A1h`, times out; see below) |
| ~0.3 s | first boot: "Read protection is now: Level 1", waits for the power button |
| `replug` (at ~1.9 s in `boot.wlt`) | |
| +0 – ~14 s | the bootloader checks the firmware, the main firmware starts and creates its file systems (internal flash, the QSPI NOR) |
| 16.0 s | LVGL draws "Choose your PIN code" |
| +7.7 s after the PIN is confirmed | "Processing... Setting up PIN code" (internal flash writes) |

The same on 0.0.28 and 0.0.30 (2026-12-10: `boot.wlt` 16 010 ms). On
rsemu 0.0.27 (with the stop-gaps 0.0.28 made unnecessary) the first start
took about 145 s of virtual time; the slow flash programming of
[rsemu#175](https://github.com/rsemu/rsemu/issues/175) is gone (a word
program at the datasheet's tPROG): setting up the PIN takes 7.7 s, where
it took about 50 s. Of `restore.wlt`'s 195 s, 94 s is typing the twelve
words at the keyboard's pace.

Wall time is about 3.5× virtual on an M-series Mac with the interpreter
(6× on a heavily loaded 64-core host).

## Stop-gaps (each goes when rsemu has the fix)

None open.

Gone with rsemu 0.0.30: the software reset as a system reset
([rsemu#210](https://github.com/rsemu/rsemu/issues/210)): `stm32f469`
sets the RCC's `system-reset = true` itself, so the board's edit that did
so is gone. Before it, 0.0.29 reset the core alone and *Scan QR code* was
dead after the firmware's "Reboot required" (checked 2026-12-08 on 1.10.5).
Re-checked on 0.0.30 (2026-12-10): `restore.wlt` passes, its PSBT read
through the GM65 after that reboot, so the scanner comes back with the
machine's system reset.

Gone with rsemu 0.0.28: the core clock following the RCC
([rsemu#153](https://github.com/rsemu/rsemu/issues/153)), byte stores
to the flash registers
([rsemu#171](https://github.com/rsemu/rsemu/issues/171)), and the QSPI
NOR read as a Micron part
([rsemu#183](https://github.com/rsemu/rsemu/issues/183)).

## Board wiring

| what | where | source |
|---|---|---|
| panel | DSI Host → OTM8009A (480 × 800), LTDC, DMA2D, SDRAM on FMC `SDNE0` | rsemu `stm32f469` (UM1932) |
| touch | FT6x06 on I2C1 at `0x38`, `INT` on PJ5 | rsemu `stm32f469` (UM1932) |
| QSPI NOR | N25Q128A, 16 MiB | rsemu `stm32f469` (UM1932) |
| QR scanner | Arduino D0 (scanner TX) and D1 (scanner RX): PG9 (USART6_RX) / PG14 (USART6_TX), USART6 (the firmware reads codes there) | Specter docs/assembly.md (wiring photo); the pins from UM1932 Rev 5 Table 5 (CN7 pins 1, 2) |
| microSD | SDIO; card detect PG2, low with a card in, high otherwise | UM1932 Rev 5 §4.8 and Table 11 (CN9 pin 10, `MicroSDcard_detect`) |
| USB | OTG FS (micro-USB CN13); VBUS sensed on PA9 (OTG_FS_VBUS), tied high since the host end is always plugged in | UM1932; the pin name `USB_VBUS` from MicroPython's `STM32F469DISC` board (MIT) |

## Driving the UI

The PIN keypad is scrambled on every screen (the order comes from the TRNG,
so it is the same on every run of a machine seed, but differs between the
"Choose" and "Confirm" screens and with any change in timing). A scenario
reads the digits off the screen and taps them: `tap-match D` over the ten
key cells (three columns of 160 px from x = 0, rows of 120 px from y = 220,
the tenth digit in the middle of the bottom row; the bottom left is the
erase key), with a glyph font of the keypad's digits. The font is a render
of the firmware's, so it stays out of the repository; learn it from the
"Choose your PIN code" screen of `boot.wlt` (`choose-pin.png`), one cell at
a time, reading the digits off the picture:

```sh
F=~/.local/share/wltemu/glyphs/specter-diy.glyphs
wltemu glyphs learn $F choose-pin.png --region 0,220,160,120 --text 0
wltemu glyphs learn $F choose-pin.png --region 160,220,160,120 --text 3
# ... the other eight cells, then check:
wltemu glyphs show choose-pin.png --font $F --region 0,220,480,480
```

`onboarding.wlt` reads the generated recovery phrase with the same font
file, which then also holds the phrase's lowercase letters (the table's
typeface is anti-aliased, but binarises the same on every frame). Learn
them from its `new-phrase.png`, one word cell at a time (the words at
x = 60, rows of 34 px from y = 105; the TRNG gives the same twelve words
on every run of the machine seed), and check with `wltemu glyphs show
new-phrase.png --font $F --region 60,105,175,408`. The reader spaces
narrow letters apart, so the scenario reads each cell with `nospace`.
The words are the same on every run of one rsemu, not across rsemu
releases: on 0.0.33 (2026-12-13) the phrase became "skirt cupboard
collect myth will fringe paper adult kidney regret negative nephew", and
its `h`, `w` and `f` had to be learned (the first run failed on them as
`�`; with them `onboarding.wlt` passes, 112 s virtual). `boot.wlt`,
`restore.wlt` and `passphrase.wlt` pass on 0.0.33 unchanged (16, 195 and
202 s virtual). On the rsemu 0.2 crates (2026-12-13) all four pass again,
from power-on, with the same virtual times (16.01, 195.23, 112.04 and
202.47 s) on the interpreter and the JIT.

The passphrase keyboard (Settings, "Enter passphrase"): rows at y = 512
(digits), 576 (q-p), 640 (`#@`, a-l), 702 (shift, z-m, erase), 765
(Back, space, Done at (397, 765)), ten 48 px keys a row; the shift key
(28, 702) turns the letters to capitals and stays. Its text field's
cursor blinks, so the screen never settles while it is open.

A key generated on the device makes its default wallet at the first host
request: "Processing host data..." shows for a few seconds before the
address of `showaddr`.

Taps are 200 ms down and 800 ms apart (`keytime 200ms 800ms`): the firmware
redraws after each key (the anti-phishing words, the phrase being typed)
and misses a finger that comes and goes during the redraw, as it would on
the device under a fast typist. The recovery keyboard is QWERTY, keys at
fixed places (rows at y = 573, 637, 701), typed with `multitap` with one
letter per key; "Next word" at (237, 765), "Done" at (397, 765). The
"Processing..."/"Generating keys..." dialogs are waited out on their top
strip (`region 45 205 390 20`).

USB: off at boot (`boot.py`: `pyb.usb_mode(None)`), switched on in *Device
settings → Communication → USB communication* (toggle at (237, 204),
Confirm, Close), which asks for a reboot; after it the PIN is entered again
and the key loaded again (the key is not stored unless the user saves it).
Then Specter's text commands of `docs/communication.md` (`fingerprint`,
`xpub <path>`, `showaddr <type> <path>`, `sign <psbt>`): `usb line TEXT`
sends a line, the device answers `ACK` and then the result, which
`capture NAME usb` takes. `showaddr` shows the address with a QR code and
answers once the screen is closed (Close at (240, 734)).

The QR scanner: *Scan QR code* (240, 439) on the main menu, then `qr TEXT`
(the PSBT in Base64); "Parsing..." and then the review (Confirm at
(355, 734)); "Signing..." and then "Transaction is signed!" with the signed
PSBT as a QR code on a white card, which `capture NAME qr` reads off
the frame. The signed PSBT
carries only the transaction and the partial signatures, as Specter's
`docs/communication.md` says; `btc psbt ... spends ...` finalizes and
verifies it from the spent outputs given.

Sources read for the Shield (MIT): its `shield/` and `shield-lite/`
folders (schematics, BOM), `docs/shield.md`, `docs/shield-lite.md`,
`src/keystore/memorycard.py` and `src/keystore/javacard/`, the `uscard`
module (diybitcoinhardware/f469-disco `usermods/scard`), and
cryptoadvance/specter-javacard's applets.

Sources read for this (MIT, after the black-box runs): Specter's
`docs/communication.md`; `boot/main/boot.py`, `src/main.py` and
`src/platform.py` (v1.10.5) for the storage paths and `usb_connected()`
(the VBUS pin); `src/hosts/usb.py` for the USB host's line protocol and its
CTS flow control; the `STM32F469DISC`
board of its MicroPython fork (`diybitcoinhardware/micropython`,
`ports/stm32/boards/STM32F469DISC/`, `ports/stm32/qspi.c`, `main.c`) for
how `/qspi` is mounted and read.

## Specter Shield

The Shield (specter-diy `shield/`, MIT: its BOM, `01_Structure_Diagram`,
`02_Power`, `03_Peripherals`; docs/shield.md) is a board on the DISCO's
Arduino headers with a GM65-S scanner, a smartcard slot behind an
**ST8034HNQR** smartcard interface, and a battery (BQ25060 charger,
STC3100 gauge on I2C1 at 0x70, a TPS63060 to 6.5 V, a power button with a
hold line on PB15 and its press on PB1). The **Shield Lite**
(docs/shield-lite.md, "Work in Progress") keeps the scanner and the slot
(an ST8034HNQR or ST8034ATDT design, both in `shield-lite/`) and drops the
battery.

**The slot, as the firmware drives it** (Specter `src/keystore/javacard/
util.py`, and its `uscard` module: diybitcoinhardware/f469-disco
`usermods/scard`, MIT; all read): USART2 in Smartcard mode (`CR3.SCEN`,
9 bits with even parity, 1.5 stop bits, guard time 16, NACK off, the card's
clock PCLK1 / 2·PSC at most 5 MHz, 372 clocks an ETU), I/O on PA2 (open
drain) and CLK on PA4; RST on PG10 (low: reset), power on PC5 (low: on,
the ST8034's CMDVCCN), presence on PC2 (high: a card, the ST8034's OFFN,
read with a pull-down). The schematic agrees as far as its text goes:
the Arduino headers bring PA2 (USART2_TX, CN6), PA4 (USART2_CK, CN7), PC2
and PC5 (CN7) and PG10 to the Shield, beside its SC_IO, SC_CLK, SC_nOFF,
SC_nCMDVCC and SC_RST nets; which net meets which pin is read from the
firmware, not traced on the drawing [?]. The driver hears its own characters on the one
line and drops them (`suppress_loopback`), reads the ATR until 200 ms of
silence, sends a PPS for T=1 when TA2 is absent, sets IFSD to 254 and then
exchanges T=1 blocks (LRC, chaining, R-blocks, RESYNCH).

**The firmware** (`src/keystore/memorycard.py`, `src/keystore/javacard/
applets/`, read): with a card in at start-up the `MemoryCard` keystore is
taken before the SD one: it selects the applet (AID `B00B5111CB01`),
opens its secure channel ("es": an ephemeral host key against the card's
static secp256k1 key, the card's nonce, keys `SHA-256("card_aes"|...)`,
AES-256-CBC, HMAC-SHA256 truncated to 14 bytes, the card's ECDSA
signature over its nonce and MAC), reads the PIN status, and sets or
checks the PIN on the card (as SHA-256 of the PIN). The anti-phishing words
come from the device's secret and the card's key. "Smartcard storage"
saves the key's entropy to the card, encrypted with a key only the device
holds (`tagged_hash("scenc", secret)`) or in plain text; "Load key from
smartcard" reads it back after the PIN.

**The model** (`machines/specter-shield.board`, appended to the DIY's
wiring; `src/wallet/specter/smartcard.rs`): USART2 moves from the MCU
file's console to a `scard` link, under `timing = "brr"` on PCLK1 with
`smartcard-echo`; `specter.smartcard` takes CMDVCCN and RSTIN and drives
OFFN. Two declared stand-ins in it:

- the **ST8034** as its three logic pins, a **stop-gap** for
  [rsemu#307](https://github.com/rsemu/rsemu/issues/307): powered while
  CMDVCCN is low, reset while RSTIN is low, OFFN high with a card in. Its
  activation sequence, supply selection, clock divider and faults are not
  modelled.
- the **card**: ISO/IEC 7816-3 (an ATR, the PPS echoed, T=1 with LRC,
  chaining both ways, IFS, RESYNCH and ABORT S-blocks, R-blocks for a bad
  block) and, at APDU level, Specter's `MemoryCardApplet`
  (cryptoadvance/specter-javacard, MIT, read): SELECT, `GET_CARD_PUBKEY`,
  the secure channel in its three modes, `GET_RANDOM`, `CLOSE`, and inside
  the channel echo, random, the PIN commands (status, unlock, lock,
  change, set, unset; ten attempts, kept across power cycles) and the
  255-byte storage, with the applet's error codes. The JCOP card OS cannot
  run, so this is a **protocol-level stand-in**. Its static key and its
  randomness are **minted** from the machine seed (`seed`), never a real
  card's; its EEPROM (key, PIN, attempts, secret) is in the save state and
  survives a power cycle of the board.

The ATR is JCOP's published form with "JCOP3" as its historical bytes
[?]: the J3H145's own was not captured. A card is in from power-on and
comes out and goes back in by hand (`Wallet::smartcard`; the web UI's
board panel): OFFN follows, and a card pulled while running stops as at a
deactivation. Not modelled: the ST8034's own emergency deactivation on a
card pulled while active (the MCU sees OFFN fall, nothing more), the ATR's delay and the card's
processing time (it answers at once: a JCOP takes tens of milliseconds for
an ECDH), WTX, parity errors, the card's clock as a wire, GlobalPlatform
card management, and the battery: the STC3100 gauge does not answer, so
the firmware shows no battery level (`platform.get_battery_status`), on
the Shield as on the Lite, which is right only for the Lite.

**Run** (2026-12-16, 1.10.5): `smartcard.wlt` from power-on, 210 s
virtual: the first PIN screen reads "using smartcard" at 16.6 s (the DIY's
at 16.0 s: the card's connection and channel), the PIN set on the card,
"abandon x11 about" typed in, the key saved to the card encrypted, a power
cycle (the same anti-phishing words), the PIN, "Load key from smartcard",
and the phrase shown again checked against its fingerprint, 73c5da0a.

## Not modelled / open questions

- The panel's DDB read (`A1h`): the bootloader reads five bytes and accepts
  `01 8B 80 09`; rsemu's OTM8009A does not answer it, so the read times out
  (HAL's 1000-tick wait) and the bootloader falls back to its other panel
  set-up. Costs time, changes nothing visible. To file upstream once the
  datasheet value is confirmed.
- The scanner is modelled at its serial protocol: no picture is decoded,
  so a code the module would fail to read (too dense, animated faster than
  it scans) reads anyway.
- The power button: "Press power button to reboot" is a power cycle (the
  `replug` step). The DISCO's reset (NRST) and user (PA0) buttons are not
  inputs yet.
- The Shield's battery (BQ25060, STC3100 gauge, power button and hold
  line) is not modelled; its smartcard slot is (*Specter Shield*). The
  ST8034 waits for rsemu#307. Which card Specter users run (J3H145 is the
  one the applets are tested on) and its real ATR [?]; whether the Shield
  Lite fits its ST8034 in QFN or SO, and its scanner (GM65 or GM805) [?].
- rsemu's JIT (`wltemu --engine jit`, docs/automation.md "Engines"): faster
  than the interpreter since rsemu 0.0.30 closed
  [rsemu#220](https://github.com/rsemu/rsemu/issues/220) (blocks through
  the SRAM remap alias, refused pages stepped as the interpreter does).
  Measured on rsemu 0.0.31 (2026-12-10), one build with the `jit` feature
  (`cargo build --release --features jit`), each scenario from power-on on
  either engine, one after the other, on a shared host at a load of 20 to
  30: `boot.wlt` (16 s virtual) 48.9 s interpreter / 38.4 s JIT (x1.27),
  `restore.wlt` (195 s) 588 / 484 s (x1.21), `onboarding.wlt` (112 s)
  343 / 273 s (x1.26), `passphrase.wlt` (202 s) 591 / 439 s (x1.35). The
  same virtual times and final screens on both, every check passing. On
  0.0.29 the JIT had been slower (3 s from power-on: 13.2 s interpreter,
  18.2 s JIT), nearly every instruction of the bootloader, run from SRAM
  through the remap at `0x0`, stepped by the interpreter in a block's
  place at a cost above the interpreter's own.
  Re-checked on the rsemu 0.2 crates (2026-12-13, rsemu-cpu-arm 0.2.2;
  the same kind of build, each pair run side by side on a shared host at
  a load of about 30): `boot.wlt` (16.01 s virtual) 46.1 s interpreter /
  41.2 s JIT (x1.12), `restore.wlt` (195.23 s) 543 / 438 s (x1.24),
  `onboarding.wlt` (112.04 s) 350 / 295 s (x1.18), `passphrase.wlt`
  (202.47 s) 661 / 540 s (x1.22). The same virtual times and final screen
  hashes on both engines, every check passing: the JIT stays a speed knob
  only, as fast relative to the interpreter as on 0.0.31.
