# Krux (Kendryte K210 boards)

Catalog ids `krux-m5stickv` and `krux-amigo`, on rsemu's own `m5stickv`
and `maix-amigo` machines (the `k210-soc` base and each board's parts);
and `krux-dock`, `krux-cube`, `krux-yahboom`, `krux-wonder-mv`,
`krux-wonder-k`, `krux-tzt` and `krux-embed-fire`, on wltemu's
`machines/krux-*.machine`, which extend the same `k210-soc` (*Hardware:
the other boards*). One glue for all nine, `src/wallet/krux.rs`, with a
table of what differs per board; release format `src/firmware/krux.rs`.
Scenarios: `scenarios/krux/` (M5StickV, buttons), `scenarios/krux-amigo/`
(Maix Amigo, touch), `scenarios/krux-touch/` (the five 240 x 320 touch
boards, one set run with `--model`), `scenarios/krux-dock/` (the
encoder) and `scenarios/krux-cube/` (the three-way button).

## Provenance

Krux (`selfcustody/krux`), its MaixPy fork (`selfcustody/MaixPy`) and Kboot
(`selfcustody/Kboot`) are MIT / Apache-2.0: licence-safe to read. Hardware
docs come first (M5Stack's M5StickV page, the Kendryte K210 datasheet, the
parts' data sheets); MaixPy's board code was read for the pads the firmware
routes, and Kboot's stage-1 source for what it needs of the ROM. Facts not
confirmed against a schematic carry `[?]`.

## Hardware: M5StickV

rsemu's `machines/m5stickv.machine` carries the whole board, from M5Stack's
schematic (`k210_CAMv2.pdf`); wltemu adds nothing to it.

| part | wiring | in the model |
|---|---|---|
| Kendryte K210 | 26 MHz crystal, 16 MiB NOR on SPI3 | rsemu `k210-soc` |
| ST7789, 1.14" 135 x 240 | SPI0 (SCL IO19, SDA IO18, CS IO22), D/CX IO20, RST IO21; glass at column 52, row 40 of the controller's RAM | `sitronix.st77xx` |
| AXP192 | I2C0 at 0x34 (IO28/IO29); backlight on LDO2/LDO3; the power key | `xpowers.axp192`; its PEK is the host port `pek`, the `power` button |
| OV7740 | the DVP; SCCB on IO40/IO41, driven from I2C2; product ID 0x7742 | `camera.sensor` (`ov7740`), scene `camera` |
| buttons A and B | IO36 (A, front) and IO37 (B, side), to ground | a 1 x 2 `keypad.matrix` (`A`, `B`) |
| TF card | SPI on IO30-IO33 | not modelled (MaixPy prints `mount sdcard failed`) |
| MPU6886, microphone, speaker, RGBW LED | | not modelled |

Buttons: `a` (front) = enter, `b` (side) = next, `power` = previous, as Krux
uses them.

## Hardware: Maix Amigo

rsemu's `machines/maix-amigo.machine` (rsemu 0.0.29, rsemu#196) carries the
board; wltemu adds nothing to it. Sipeed's schematic was not to hand
upstream either: the wiring is MaixPy's Amigo config and Krux's
`maixpy_amigo` `board.py`, so the machine file marks it `[?]` where no
drawing confirms it.

| part | wiring | in the model |
|---|---|---|
| Kendryte K210 | as the StickV | rsemu `k210-soc` |
| ILI9486, 3.5" 320 x 480 IPS | SPI0 in octal frame format as the 8080 8-bit bus, CS IO36, WR IO39, RST IO37, D/CX IO38 | `ilitek.ili9488` (`variant = "ili9486"`, `mirror = true`, `address-order = "window"`) |
| AXP173 | I2C0 at 0x34 (SCL IO24, SDA IO27) | `xpowers.axp192` (`variant = "axp173"`) |
| FT6x36 touch panel | I2C0 at 0x38, INT IO33 | `focaltech.ft6x06` (X from the glass's left edge), host port `touch` |
| OV7740 (rear) | the DVP, SCCB from I2C2 `[?]` | `camera.sensor` (`ov7740`), scene `camera` |
| buttons A, B, C | IO16 (enter), IO20 (next), IO23 (back), to ground | a 1 x 3 `keypad.matrix` |
| TF card, ESP8285, front camera, speaker, microphones, LEDs | | not modelled |

The catalog lists the buttons `a`, `b`, `c` and the touch panel; a touch
is a `Wallet::input` `Touch` in the display's pixels (the web face's
screen takes clicks, scripts use `touch x y`). The AXP173's power key is
not wired to a host input (upstream does not model it as one).

Krux on a touchscreen lays every menu out as full-width bands (a tap
anywhere in a band selects it) and its keypads as grids of cells, so the
Amigo's scenarios tap instead of counting presses.

### The panel's mirror

Krux's Amigo setting "Mirror X Coordinates" (`flipped_x`, on by default)
makes its `Display` draw every string, rectangle and line at `width - x -
w` (`krux.display`), and it sets the ILI9486's MADCTL MX (`lcd.mirror`).
On a real Amigo on those defaults the text is upright and every element
sits where Krux lays it out ("Esc | Go", keypads "a b c d e", Go bottom
right).

Up to rsemu 0.0.29 the model followed the ILI9486 data sheet's §9.3 (MX
moves the window to `319 - x` and reverses its pixels together), which
with Krux's defaults left every position mirrored on the glass: "Go |
Esc", rows right to left, and the overlays Krux draws over a centred line
(an address's alternate groups, the PSBT summary's highlighted headings)
landing at the mirrored place and scrambling the text. The scenarios then
tapped mirrored positions (the touch panel had `mirror-x` to match) and
read addresses only from their QR codes.

Fixed in rsemu 0.0.30 ([rsemu#212](https://github.com/rsemu/rsemu/issues/212)):
`ilitek.ili9488` takes `address-order = "frame" | "window"`, and
`maix-amigo` sets `window` (MX reverses the pixels within a window that
stays where CASET put it, on a mirrored module), the one reading under
which Krux's defaults show as Krux's authors and users see them; the
touch panel reports X from the glass's left edge. Krux's troubleshooting
guide ("Buttons in the Wrong Order") says some Amigo panels behave the
data sheet's way: `-p lcd-address-order=frame` models those. The
scenarios now tap where Krux lays things out and read addresses and the
summary as text, as the StickV's do.

## Hardware: the other boards

Every `krux-v*.zip` also carries `maixpy_<board>/` for seven more K210
boards. rsemu has no machine for any of them (rsemu#298 asks for them
upstream), so each is a wltemu `.machine` that `include`s rsemu's
`k210-soc.machine` and `extends` it, as rsemu's own boards do: the panel
on SPI0, the camera on the DVP with its SCCB from I2C2, the touch panel or
PMU on I2C0, the buttons on their pads. The source for every pad is
Krux's per-board configuration, which the release itself runs (the
`board.py` of `selfcustody/MaixPy`'s `projects/maixpy_<board>/`, MIT),
with Krux's `display.py`, `touch.py`, `touchscreens/`, `input.py`,
`rotary.py`, `camera.py` and its parts page (`docs/parts.en.md`) for
which part each board carries; no maker's schematic was to hand, so what
only the firmware says is marked `[?]` in the machine file.

| board (`maixpy_`) | panel | touch | camera | input | PMU |
|---|---|---|---|---|---|
| Maix Dock (`dock`) | ST7789 2.4" 240 x 320, TN [?]; RST IO37, D/CX IO38 | none | GC0328 | click-encoder: push IO9, contacts IO10/IO11 | none |
| Maix Cube (`cube`) | ST7789 1.3" 240 x 240 IPS, the glass turned a quarter (`mount = "anticlockwise"`) [?] | none | OV7740 (ID 0x7742) | A IO10 enter, B IO16 next, C IO11 previous | AXP173, I2C0 on IO30/IO31 |
| Yahboom K210 module (`yahboom`) | ST7789 2" 240 x 320 IPS; RST IO23, D/CX IO31 | FT6x36 0x38, INT IO22 | GC2145 (v1.1; v1.0 has an OV2640) [?] | B IO16 next, C IO17 previous | none |
| WonderMV (`wonder_mv`) | ST7789 2" IPS; RST IO21, D/CX IO8 | FT6x36 0x38, INT IO41 | GC2145 | A IO26, B IO47 | none |
| WonderK PRO (`wonder_k`) | ST7789 2.8" 240 x 320, no INVON: normally white [?]; RST IO36, D/CX IO37 | GT911 0x5D, INT IO26 (RST IO29 not modelled) | GC2145 | A IO25, B IO31 | none |
| TZT (`tzt`) | ST7789 2" IPS; RST IO39, D/CX IO37 | FT6x36 0x38, INT IO22 | GC2145 (or GC0328) [?] | A IO16, B IO12, C IO11, X IO13 (Krux reads no X) | none |
| Embed Fire (`embed_fire`) | ST7789V 2.4" IPS (MaixPy's `lcd_type` 6 sequence sends INVON); RST IO29, D/CX IO27 | CST816S 0x15, INT IO15 (stand-in below) | GC2145 (units ship with it or an OV2640; the OV2640 waits for rsemu#306) [?] | B IO16 | none |

On a touch board Krux enters with a tap and has no A; a board without C
has no "previous" (the PMU power key that stands for it on the StickV is
not there). Not modelled on any: the TF card, LEDs, backlight PWM (rsemu's
panels have no backlight to dim), microphones and speakers, serial
connectors.

Embed Fire ships with an OV2640 or a GC2145 camera. Its machine has the
GC2145 for now: rsemu's OV2640 comes out of reset with the DSP register
bank selected, where the datasheet's `RA_DLMT` default (`0x7F`) selects
the sensor bank, so MaixPy, which reads the product ID without selecting
a bank, finds no sensor ("Camera not found"; rsemu#306).

Three parts are declared stop-gaps:

- **The panel's bus.** These modules sit on the 8-bit 8080 bus, which
  MaixPy drives as SPI0 in octal frame format (`oct = true`), as on the
  Amigo. rsemu's `sitronix.st77xx` takes `i8080-8` only as a mapped region,
  not on a named SPI bus, so the machines declare `spi4` on `spi0`: the
  same bytes and the same D/CX pin. The one difference, RAMCTRL's ENDIAN,
  is a command MaixPy never sends (rsemu#296).
- **Embed Fire's CST816S.** rsemu has no model (rsemu#297). Its touch
  report is register for register the FT6x06's first point (`01h`
  gesture, `02h` count, `03h`-`06h` X and Y with the event in `03h` bits
  7:6), so a `focaltech.ft6x06` at 0x15 with `mirror-x` (Krux takes X as
  `240 - x`) answers what Krux's `cst816.py` reads. Krux reads a touch
  only from a "contact" report, which the stand-in gives from its second
  scan of a touch on.
- **The Dock's encoder.** rsemu has no rotary encoder (rsemu#283). Its two
  contacts are keys of the board's `keypad.matrix`, and the glue turns a
  press of `cw` or `ccw` into the four contact changes of one quadrature
  cycle, 20 ms apart (the save state carries a detent under way). Krux's
  `rotary.py` reads both contacts in a GPIO interrupt handler that
  MicroPython runs between its 10 ms polls: with changes 5 ms apart the
  first detent after boot was lost every time (changes read together),
  at 20 ms every detent counts once (inside the 80 ms debounce). `cw`
  is Krux's "next"; which way that is on a given KY-040 depends on how it
  is wired [?].

## Firmware and boot

Releases: GitHub `selfcustody/krux`, `krux-v<version>.zip` (the catalog
pattern `krux-v*.zip`). Each holds `maixpy_<board>/` with `firmware.bin`
(MaixPy with Krux frozen in) and `kboot.kfpkg`, the package Krux's flasher
writes: a zip with `flash-list.json` naming Kboot stage 1 at 0, stage 2 at
0x1000, its configuration at 0x4000 and 0x5000, MaixPy at 0x80000, each
wrapped in kflash's header where `sha256Prefix` says so. Releases from
v25.09.0 carry GitHub digests; older zips have none (their `.sha256.txt`
and signature are not checked yet), so the fetcher does not offer them.
`wltemu` accepts the release zip or a board's `kboot.kfpkg`.

The board programs the NOR exactly as the flasher would, and boots the
real chain: rsemu's boot ROM model checks and loads Kboot stage 1 from
flash address 0, Kboot prints its banner (`K210 bootloader by LoBo
v.1.4.1`) through the ROM's `printf`, reads its configuration, checks
MaixPy at `0x80000` and starts it. (Until rsemu 0.0.28 this could not run
— [rsemu#166](https://github.com/rsemu/rsemu/issues/166) — and the
ROM model loaded MaixPy directly as a stop-gap; that is gone.)

## Status

v26.11.0: Kboot starts MaixPy, which formats SPIFFS on the fresh NOR,
finds the OV7740, and Krux draws its splash at about 2.4 s of virtual time.
The login menu, the camera scanner (it decodes a `camera qr` code of the
12 words within a second), the loaded wallet's home menu and the address
list and address screens all work. About x0.04 of real time on the
interpreter.

`scenarios/krux/restore-camera.wlt` **runs**: through the disclaimer, Load
Mnemonic -> QR Code, the words as a QR code, the fingerprint checked on the
words screen and in the status bar, Load Wallet, Address -> List Addresses
-> Receive -> the first address, read as text and from its QR code
(`capture QA qr`, wltemu's screen QR reader), both checked against the
words by `btc address`.

`scenarios/krux/sign-psbt.wlt` **runs**: Sign -> PSBT -> Load from camera,
`unsigned.psbt` (the Coldcard scenarios' one) as three pMofN codes held in
turn in front of the lens until Krux has them all, the summary's amounts
(inputs, spend, change, fee) and the spend address checked on the screen,
Sign to QR code, and the signed PSBT read off Krux's animated codes as they
cycle (`capture SIGNED qr parts`): `btc psbt` finalizes it, the input's
signature verifies under Bitcoin Core's script rules and the outputs are
the ones asked for.

`scenarios/krux/sign-psbt-ur.wlt` **runs**: the same PSBT in as a
`crypto-psbt` UR (seven fountain parts of 159 characters, upper case, in
alphanumeric-mode codes, as a phone wallet shows them; `qrparts PARTS ur
60 $PSBT` cuts them with outscript's encoder), the same review, and the
signed PSBT read back as Krux shows it, a UR again (25 parts as it cycles;
`capture SIGNED qr parts` fountain-decodes them through outscript).

`scenarios/krux/sign-psbt-bbqr.wlt` **runs**: the same PSBT in as BBQr
(five `B$ZP` parts of 104 characters, deflated, alphanumeric-mode codes:
Krux's BBQr parser refuses a byte-mode part), the same review, and the
signed PSBT read back as seven BBQr parts, joined and inflated. Krux draws
the last of them (version 2-M, mask 5) with its bottom-right module light
where the masked mode bit says dark, one codeword a reader must correct
(*Open questions*); the screen reader corrects it, as a phone would.

`scenarios/krux/new-mnemonic-camera.wlt` **runs**: New Mnemonic -> Via
Camera -> 12 words, a picture of random colours in front of the lens
(`camera noise`, the same every run), Krux's entropy estimate ("Good"),
its Shannon figure and the SHA-256 of the snapshot, then the new words: all
12 read off the editor (the twelfth sits under the Go button, which hides
the end of a long word; four letters name a BIP-39 word), checked as a
mnemonic and against the fingerprint above them and on the wallet card
("No Passphrase"), the wallet loaded, and its first receive address read
as text and from its QR code, checked against the words.

`scenarios/krux/new-mnemonic-dice.wlt` **runs** (2026-12-08): New
Mnemonic -> Via D6 -> 12 words, 50 rolls typed on Krux's keypad with the
buttons (a `repeat 50` over the roll string: power wraps the cursor from
"1" to Go, `repeat $D` presses of B land on the digit, A enters it; each
roll checked in the title, "Rolls: N"), Go, the rolls read back off
Krux's panel, its Shannon figure (126 bits), the SHA-256 of the roll
string on its screen, then the words: read off the editor, a valid
mnemonic, and the fingerprint on the editor and the wallet card is both
theirs and that of the mnemonic computed outside the emulator from the
SHA-256 of the rolls (Krux's `dice_rolls.py`: the words are BIP-39 of the
hash's first 16 bytes), as is the first receive address, text and QR.
The rolls were chosen for 126 bits by Krux's measure (its floor, 128
less 2) and no arithmetic pattern, so no "Proceed anyway?". 190 s of
virtual time, about 40 minutes on a busy host (the rolls are about 175
presses); `checkpoint krux-dice-rolled` keeps the state after the rolls.
Since 2026-12-13 each new keypad gets 1 s of still screen before the next
press, not 700 ms (205 s virtual): on rsemu 0.0.33 the 19th roll's power
press was dropped, deterministically, and a 2 entered for a 1. Krux's
`input.py` (MIT) clears the buttons' latched events when it starts
waiting for a press, and the AXP192 latches a short press of the power
key only on release, so a press that ends before Krux waits is lost, on a
unit as here; 1,000 ms of stillness, or the key held 300 ms, was taken.

**Traced (2026-12-13): the press falls in a hole of MaixPy's own power-key
polling, not a late keypad, and not the garbage collector.** Save states
from the 700 ms version of the scenario (before the 18th roll's A press,
and the same with 1 s waits), then A pressed and the power key pressed
80 ms at swept times after it, 0.5 ms steps, the harts' PCs sampled:

- The 19th keypad is drawn 119 ms after the A press and the screen is
  still from then on, as for every other roll.
- A power press is taken if it starts up to 890 ms or from about 1000 ms
  after the A press; one that starts between about 891 and 990 ms (its
  release 971 to 1070 ms) is lost, every time. One 100 ms window, then
  presses are taken again (1050 to 1800 ms all taken). From the 1 s
  history, presses at 300 to 1700 ms are all taken. The scenario's
  press came 700 ms after "Rolls: 18" was read, which put it in that
  window.
- MaixPy's StickV `pmu.py` (selfcustody/MaixPy, MIT) reads the power key
  in a 100 ms periodic timer: it reads AXP192 IRQ status 3 (46h), writes
  FFh to clear it, and sets a module flag to PRESSED when the short-press
  bit is set, RELEASED otherwise; `PMU_Button.event()` turns that flag
  into an event when Krux polls it. The AXP192 latches a short press on
  release (its data sheet's PEK behaviour, which rsemu models), so a
  press is PRESSED for exactly one timer tick, and Krux must poll the
  flag within that tick, outside the `flush_events()` calls with which
  `_wait_for_press` drops what came before. The lost window is exactly
  one tick wide: the press latched before the tick at about 1080 ms is
  never seen, the one latched before the next tick is.
- Not the garbage collector: MicroPython's mark and sweep loops are at
  0x80011E48-0x80012310 in v26.11.0's StickV image (from the image's
  code: the allocation table read two bits a block, `(atb[b/4] >> 2(b%4))
  & 3`, as in `py/gc.c`), and a `gc.collect()` shows there as 10 ms of
  samples; the window has none (one 0.5 ms sample, as in any 100 ms).

So it is Krux's and MaixPy's own timing on the emulated board: what Krux
does during that one tick that keeps it from seeing the flag was not
identified (its PCs then are those of the input loop around it). A real
StickV runs the same code, so a press timed the same way after the 18th
roll would be lost there too, unless its CPU's timing differs from
rsemu's K210 enough to move the tick [?]. The scenario's 1 s wait (and 300 ms hold)
stays.

`scenarios/krux/passphrase.wlt` **runs**: the abandon words, then on the wallet
card Passphrase -> Type BIP39 Passphrase, and TREZOR typed on Krux's
keypad with B, power and A (lower case, "ABC" to upper case, each letter by
walking the cursor), the passphrase seed's fingerprint checked where Krux
shows it, on the card ("Passphrase (6)") and in the status bar, and the
first receive address of the passphrase wallet, as text and as a QR code.

The scenarios share `boot.inc` (to the login menu, `checkpoint
krux-login`), `words-abandon.inc` (the abandon words through the camera,
to the wallet card, `checkpoint krux-abandon-card`), `load-abandon.inc`
(the loaded wallet, `checkpoint krux-abandon`), and for signing
`sign-start.inc` (to Load from camera, `$PSBT`) and `sign-review.inc` (the
summary, spend and change, Sign to QR code), so `--prefix-state` skips
the boot.

### Maix Amigo

v26.11.0's `maixpy_amigo` build boots the same real chain on rsemu's
`maix-amigo` (Kboot, MaixPy, the disclaimer at 3.2 s of virtual time, the
login menu at 5.8 s), and every Krux flow the StickV runs runs here, driven
by taps on the touch panel. About x0.05 of real time on the interpreter
(30 s of virtual time in 9 minutes), less on a busy host. The seven
scenarios in `scenarios/krux-amigo/` are the StickV's, ported (14 to 23 s
of virtual time each, the dice one 55 s; each run's final screen hash is
the same from a cold boot and from a prefix state):

- `restore-camera.wlt` **runs**: the abandon words as a QR code through
  the camera, the fingerprint read off the words screen, Load Wallet, and
  the first BIP-84 address read as text (its three lines of groups) and
  from its QR code, both checked against the words.
- `new-mnemonic-camera.wlt` **runs**: Via Camera with a `camera noise`
  scene, the Shannon and snapshot SHA-256 screens, the twelve words read
  off the screen (a valid mnemonic), their fingerprint and first address
  (text and QR).
- `new-mnemonic-dice.wlt` **runs**: the StickV's 50 rolls, each a tap on
  the 3 x 3 keypad, the rolls read back in the grey panel, the entropy
  (126) and the SHA-256 of the rolls on screen, and the words checked
  against BIP-39 of that hash (fingerprint and address, text and QR).
  55 s of virtual time, about 13 minutes on a busy host; `checkpoint
  krux-amigo-dice-rolled` keeps the state after the rolls.
- `passphrase.wlt` **runs**: TREZOR tapped on the keypad ("ABC", then six
  keys), the passphrase seed's fingerprint on the passphrase screen, the
  card's "Passphrase (6)", and the passphrase wallet's first address
  (text and QR).
- `sign-psbt.wlt`, `sign-psbt-ur.wlt`, `sign-psbt-bbqr.wlt` **run**: the
  same PSBT in as pMofN, UR and BBQr, every line of the summary (inputs,
  spend, change, fee and rate) and the spend address's groups, Sign to QR
  code, and the signed PSBT read off the screen in the same format and
  finalized by `btc psbt` (input verifies, outputs as asked).

Re-run on rsemu 0.0.33 (2026-12-13): all seven StickV and all seven
Amigo scenarios pass, the StickV's dice one after the keypad wait above.
The virtual times moved by 0.1 to 0.4 s against 0.0.31's (StickV: restore
14.78 s, sign-psbt 22.00, UR 30.49, BBQr 23.08, passphrase 61.83,
new-mnemonic-camera 21.47, dice 205.28 with the longer wait; Amigo:
restore 14.53, sign-psbt 19.12, UR 22.66, BBQr 20.53, passphrase 23.50,
new-mnemonic-camera 20.59, dice 54.83). On the rsemu 0.2 crates
(2026-12-14) all fourteen again, in two `wltemu matrix --versions 26.11.0
--jobs 3` runs (3163 s StickV, 962 s Amigo, from kept prefix states),
with those virtual times to the millisecond.

**What moved them: rsemu 0.0.32's camera reset, a fix** (traced
2026-12-13). wltemu built at the rsemu 0.0.31 bump and at the 0.0.32 bump
(the same wltemu, only `Cargo.toml`/`Cargo.lock` differ), then on 0.2,
each running `restore-camera.wlt`: 14.57 s of virtual time on 0.0.31,
14.78 s on 0.0.32 and on 0.2, every step after boot 200 ms later and
none before; the first to move is the disclaimer (3.06 s, then 3.26 s).
The boot consoles part at "init i2c:2", the line before MaixPy's "find ov
sensor": that is `sensor.reset()`. MaixPy's `sensor_ov_detect`
(`omv/sensor.c`, MIT) pulses the DVP's RESET pin and holds it low for
30 ms, then scans the SCCB bus; a sensor in reset does not answer, so it
takes the sensor out of reset (PWDN pulsed, RESET high, 50 ms of delays)
and scans again. On 0.0.31 the OV7740 never saw those edges (its
`pwdn`/`resetb` sink was dropped as soon as it was wired) and answered the
first scan; rsemu 0.0.32 keeps the sink and holds a wired `resetb` in reset
from power-on (CHANGELOG 0.0.32, *dev-camera*: "keep the pwdn/resetb sink
alive for the wire that holds it", "hold a wired resetb in reset from the
start"), so the first scan of every `sensor.reset()` comes back empty, as
on a StickV, whose OV7740 holds its SCCB port in reset while RESETB is
low. Krux resets the sensor at boot and again each time it starts the
camera (`Camera.initialize_sensor`), hence 0.2 s for a scenario that only
boots (the dice one) and up to 0.4 s for those that use the camera.
rsemu 0.0.33's area-averaged camera scaling moved nothing on this
scenario (0.0.32 and 0.2 agree to the millisecond on every step).

Re-run on rsemu 0.0.31 (2026-12-10): all seven StickV and all seven Amigo
scenarios pass, with the same virtual times as on 0.0.30 to the
millisecond (below); wall time on a host at a load of 20 to 30: 1.5 to 14
minutes each, the dice ones 47 minutes (StickV) and 12 minutes (Amigo).

Re-run on rsemu 0.0.30 (2026-12-10), with both fonts learned afresh from
the boards' screens: all seven StickV and all seven Amigo scenarios pass.
Virtual time, StickV: restore 14.6 s, sign-psbt 21.8 s, UR 30.3 s, BBQr
22.9 s, passphrase 61.7 s, new-mnemonic-camera 21.1 s, dice 190.1 s;
Amigo: restore 14.3 s, sign-psbt 19.0 s, UR 22.5 s, BBQr 20.3 s,
passphrase 23.3 s, new-mnemonic-camera 20.4 s, dice 54.7 s. Wall time on
a host at a load of 60 to 100 (64 cores): 3 to 15 minutes each from a
prefix state or a cold boot, the dice ones 52 minutes (StickV) and 13
minutes (Amigo). The Amigo's taps moved with the panel's fix (*The
panel's mirror*): Go and Yes are on the right, keypad rows run left to
right.

The Amigo's shared prefixes are `boot.inc` (`checkpoint krux-amigo-login`),
`words-abandon.inc` (`krux-amigo-abandon-card`), `load-abandon.inc`
(`krux-amigo-abandon`), `address.inc` (Address -> List Addresses ->
Receive -> the first address's screen, its text captured as `$A1$A2$A3`),
`sign-start.inc` and
`sign-review.inc`. Krux does not apply lens correction on the Amigo (the
StickV's `lens_corr` is StickV-only in `render_image`), so the preview is
the camera's whole QVGA frame.

### The other boards

v26.11.0's builds for the seven boards boot the same real chain on
wltemu's machines (*Hardware: the other boards*) to Krux's disclaimer in
about 4.5 s of virtual time and to the login menu in about 7 s, and the
Krux flows the StickV and the Amigo run run on them (2026-12-15):

- **The five touch boards** (Yahboom, WonderMV, WonderK PRO, TZT, Embed
  Fire) draw the same 240 x 320 screens pixel for pixel in the same 8 x 16
  font (the disclaimer hashes alike on all five), so one set of scenarios,
  `scenarios/krux-touch/`, runs on each: `model krux-yahboom` in the
  files, `--model krux-tzt` (and so on) on `wltemu script` or `wltemu
  matrix`. They are the Amigo's, their taps scaled to 240 x 320 (Krux lays
  a touch screen out in bands proportional to its height). Each board
  drives them through its own touch controller (the FT6x36, the WonderK
  PRO's GT911, Embed Fire's CST816S stand-in) and its camera (a GC2145 on
  each: Embed Fire's OV2640 variant waits for rsemu#306).
- **The WonderK PRO is the exception**: it boots and draws the first
  screen, but every tap after the first reads to Krux as a swipe
  (rsemu#304). Its GT911 model zeroes the point records in the report
  after a lift, and Krux's `gt911.py` keeps reading the point for 100 ms
  after the last interrupt without looking at the status, so the finger
  "comes up" at (0, 0): a tap at (120, 100) is a swipe left. The
  disclaimer takes any gesture, so the first tap gets through; the login
  menu takes none. Traced with `WLTEMU_KRUX_TOUCH` (*Verified by*, below)
  and the controller's status in `diag`. Its buttons (A IO25, B IO31)
  work; the scenarios wait for the model.
- **The Dock** draws the same 240 x 320 layout for buttons, so it reads
  with the touch boards' font; `scenarios/krux-dock/` are the StickV's
  scenarios with `cw` and `ccw` for B and power, and the touch boards'
  regions. Its address screen is the touch boards' to the pixel.
- **The Cube** draws as the StickV does (`has_minimal_display`, the
  same 8 x 14 font, which `krux-m5stickv.glyphs` reads) on 240 x 240;
  `scenarios/krux-cube/` are the StickV's with C for power. Every press
  there waits for a still screen: Krux holds the Cube's buttons to a
  release filter of ten polls and a 200 ms settling time
  (`need_release_filter`, `_handle_button_press`), and the StickV's runs
  of presses 200 ms apart lost presses on the Cube. The address's QR code fills its screen and Krux draws no text
  under it, so the Cube's address checks are from the code alone.

| scenario | touch boards (Yahboom) | Dock | Cube |
|---|---|---|---|
| `first-screen.wlt` | **runs** | **runs** (the encoder both ways) | **runs** |
| `restore-camera.wlt` | **runs**, 15.0 s | **runs**, 15.7 s | **runs**, 21.4 s |
| `sign-psbt.wlt` | **runs**, 19.9 s | **runs**, 21.4 s | **runs**, 28.7 s |
| `sign-psbt-ur.wlt` | **runs**, 23.4 s | **runs**, 24.9 s | **runs**, 31.2 s |
| `sign-psbt-bbqr.wlt` | **runs**, 21.0 s | **runs**, 22.5 s | **runs**, 28.8 s |
| `passphrase.wlt` | **runs**, 23.9 s | **runs**, 58.2 s | **runs**, 75.5 s |
| `new-mnemonic-camera.wlt` | **runs**, 22.6 s | **runs**, 23.0 s | **runs**, 29.8 s |
| `new-mnemonic-dice.wlt` | **runs**, 55.3 s | **runs**, 201.7 s | **runs**, 246.2 s |

(Virtual time of a run from power-on, v26.11.0; the Dock's and the Cube's
dice are the StickV's presses, 50 rolls of up to seven each, with the
StickV's second of still screen after each roll.) The dice words, and the
passphrase wallet's fingerprint and address, are the StickV's and the
Amigo's, as they must be: the same rolls, the same hash. The camera's
words differ from board to board (each sensor scales the same `camera
noise` scene its own way) and are checked against themselves.

Embed Fire's panel was first modelled as Krux's `invert=False` suggests,
a normally white glass: the picture came out as its complement. MaixPy's
ST7789V sequence for that board sends INVON itself, so the glass is IPS
(normally black), as the other IPS boards'.

#### Release matrix

`wltemu matrix --scenario <set>/first-screen.wlt --model <board>
--versions all --jobs 2` over the 21 releases the fetcher lists (22.03.0
to 26.11.0; the eight from 25.09.0 carry GitHub digests, the others are
fetched unverified), 2026-12-15, release build, prefix states kept. A
release that does not carry the board's `maixpy_<board>/` is refused as
the wrong model. The Cube, Yahboom, WonderMV, TZT and Embed Fire pass on
every release that carries them.

| board | carried by | passes | does not |
|---|---|---|---|
| Maix Dock | 22.08.0 on (20) | 24.03.0 to 26.11.0 (15); 22.08.0 and 22.08.2 on a re-run (below) | 23.09.0, 23.09.1: their encoder debounce is 50 ms (`Settings().encoder.debounce` in 23.09.1's source; the buttons' 80 ms later), shorter than the stop-gap's 60 ms detent, so a detent's last change counts again and the selection lands on Settings |
| Maix Cube | 24.07.0 on (14) | all 14 | |
| Yahboom | 24.03.0 on (15) | all 15 | |
| WonderMV | 24.09.0 on (13) | all 13 | |
| TZT | 25.10.0 on (7) | all 7 | |
| Embed Fire | 26.03.0 on (5) | all 5 | |
| WonderK PRO | 26.03.0 on (5) | none | each boots and draws the disclaimer; a tap after the first is read as a swipe (rsemu#304), at the login menu or already at the disclaimer's second page |

The Dock's 2022 releases first failed on the scenario, not the board:
it waited for "Via Camera", which their New Mnemonic menu does not have.
It now waits for "Via D20", which every release has, and 22.08.0 and
22.08.2 pass with it (`--versions 22.08.0,22.08.2,23.09.1`; 23.09.1 still
counts twice).

`first-screen.wlt` boots, takes the disclaimer where the release has one
(the 2022 and 2023 releases boot straight to the login menu), reads the
login menu and opens a menu by input (a tap on the touch boards, three
detents on and two back on the Dock, B and C on the Cube). Between
releases the screens differ in words (Load Mnemonic's sources are "Via
Camera", "Via Manual Input" in 2024, "QR Code", "Words" in 2026; the
2022 releases draw the selected entry in an outline box and have no
camera entropy): the scenario waits for what every release shares.

#### Every scenario on every touch board

`scenarios/krux-touch/`'s seven scenarios (all but `first-screen.wlt`)
with `--model` and `--versions 26.11.0`, two jobs, 2026-12-15: the
Yahboom, WonderMV, TZT and Embed Fire run all seven (the WonderMV in 22
minutes of wall time, the TZT in 23, from the touch boards' shared
prefix states; the dice one about 12 minutes each). Each board's own
touch controller and camera take the same taps and the same codes, and
every scenario ends on the same screen, to the hash, on all four (the
camera-entropy words too: the same GC2145 sees the same scene); the
virtual times differ by a few hundred milliseconds with the boot (the
WonderMV's camera start redraws the splash). The WonderK PRO is left
out (rsemu#304).

### A single code of a whole PSBT

A single camera code of the 488-character PSBT (version 14 at level M) is
not decoded, and that is Krux's own processing, not the emulated camera:
on the StickV Krux runs every QVGA frame through `lens_corr(strength=1.0,
zoom=0.56)` before `find_qrcodes` (`krux.display.render_image`, which
corrects the image in place; MaixPy's `imlib_lens_corr` samples the
source at `1/zoom` times the radius), so the whole field of view lands in
the middle 185 x 135 pixels, the region the preview shows. A version-14
code that fills 84 % of the scene's height is 73 modules in about 120
pixels there (1.6 pixels a module, checked on the preview: the symbol is
whole, quiet zone included); even filling the frame it could not reach two
pixels a module. A real StickV goes through the same steps, so it would
not read such a code either; Krux itself shows a PSBT this size as parts.
What the emulation lacks is the lens: the StickV's barrel distortion,
which the correction is there to undo, is not modelled (rsemu's camera
sees a rectilinear scene), so the corrected image of an emulated scene is
slightly pincushioned at its edges; it does not change the scale.

Verified by `tests/krux.rs` (a synthetic kfpkg in CI; a release with
`WLTEMU_KRUX_ZIP`, which prints the console and can dump registers,
continue from a save state with `WLTEMU_KRUX_STATE`, press buttons with
`WLTEMU_KRUX_KEYS`, tap the touch panel with `WLTEMU_KRUX_TOUCH` (the
touch controller's state every 10 ms of the tap) and save every new frame
with `WLTEMU_KRUX_FRAMES`; `WLTEMU_KRUX_MODEL` picks the board; the other
boards each build from a synthetic release and take every input their
catalog model lists) and
`tests/save_state.rs` (save states fork identically).

### The font

`krux-m5stickv.glyphs` (in `~/.local/share/wltemu/glyphs/`, never
committed) is learned from this board's screens: `png` the disclaimer, the
login menu, the Load Mnemonic menu, the words screen, the wallet card, the
home menu, the address list and an address, the New Mnemonic menu ("Via
D6": V, D), the snapshot's SHA-256 screen (H) and the upper-case keypad
(J, X, Y, Z), then `wltemu glyphs learn`
each with its text. Text in a grey panel (the status bar, the wallet card)
is read with a `--region` inside the panel, so that its edges are the
panel's colour; the scenario reads those with `capture ... region`.
Krux takes a button press only once a page has settled: the scenario waits
for the text, then `settle 700ms`, before each press.

`krux-amigo.glyphs` is the Amigo's own (Krux's larger font there: 12
pixels wide, 16 rows above the baseline, a menu line every 30): learned
the same way from the disclaimer, "I understand", the login, Load
Mnemonic and New Mnemonic menus, the words screens (the abandon words and
a camera mnemonic), the wallet card's panel (`--region 20,10,280,120`),
the address list and an address screen,
the home menu, the address menus and list, the entropy and SHA-256
screens, the passphrase screen (Z), the upper-case keypad's title (the
guillemets) and the PSBT summary (the bitcoin sign, `%`, `~`). Two things
do not read: the keypads (their cells' outlines join the letters into one
blob, so the scenarios read the typed text above them, not the keys), and
cyan text on the grey status bar and card panel (the fingerprint there:
cyan's luminance is within a quarter of the grey's, so the reader's
binarisation sees no ink); the fingerprint is read where Krux draws it on
black (the words screen, the passphrase screen). The menu dividers read as
dashes or as unknown glyphs (`�`, U+FFFD), which `~` matches ignore.

## Open questions

- The last BBQr part of the signed PSBT (`sign-psbt-bbqr.wlt`, version
  2-M, mask 5) has its bottom-right module light where the masked first
  mode bit is dark; one codeword wrong, which Reed-Solomon corrects (as a
  phone does). The six version-3 parts before it, whose masks leave that
  module light, read as drawn. Whether Krux / MaixPy's QR bitmap does this
  on a real StickV, or the emulated CPU computes the module wrong, is not
  known: a photo of a real StickV showing a version-2 BBQr part with mask
  5, 6 or 0 would settle it.

- The Amigo's panel (*The panel's mirror*): rsemu 0.0.30 models the
  units Krux's defaults are right for (`lcd-address-order = "window"`);
  which kind of module retail Amigos carry, and in what proportion, is
  not known `[?]`. A photo of a real Amigo on Krux's defaults showing the
  "Esc | Go" prompt would say which a given unit is.

- The other boards' parts no schematic confirmed (*Hardware: the other
  boards*, the `[?]` in each `machines/krux-*.machine`): the camera a
  Yahboom, TZT or Embed Fire unit carries (each ships with one of two),
  whether the Dock's and WonderK PRO's glass is TN (Krux leaves INVON off
  there), where the Cube's 240 x 240 glass sits in the ST7789's RAM, and
  which way a Dock builder's encoder turns for "next". A photo of each
  board's PCB, or the maker's schematic, would settle them.

## Next

- Move the seven board machines upstream (rsemu#298), and drop the
  stop-gaps as rsemu gains the ST7789's 8080 bus on SPI0 (#296), the
  CST816S (#297) and a rotary encoder (#283).
- The WonderK PRO's scenarios, once the GT911 model keeps the point
  records it does not rewrite (rsemu#304): `scenarios/krux-touch/` with
  `--model krux-wonder-k`.
- The TF card on SPI with a GPIO select.
- Checking the release signature (`SHA256SUMS.sig`, Krux's key
  `selfcustody.pem`) for zips without a GitHub digest.
