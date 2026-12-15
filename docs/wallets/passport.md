# Foundation Passport (Founder's Edition, Batch 2) and Passport Prime

Catalog ids `passport-founders` and `passport-batch2`; boards
`machines/passport-founders.board` and `machines/passport-batch2.board` on
rsemu's `stm32h753`; glue `src/wallet/passport.rs` (one wallet, the boards'
differences in its `Board`); image format `src/firmware/passport.rs`. The
Founder's Edition first, then *Passport (Batch 2)*, then *Passport Prime*
(feasibility only).

## Provenance

The firmware (`Foundation-Devices/passport2`) derives from Coldcard's (MIT +
Commons Clause) and is partly GPL: **never read** (CLAUDE.md). The hardware
is Foundation's own published design, `Foundation-Devices/passport-electronics`
(schematics, ODB++ netlist, BOMs), which is the source of every pin below,
with the parts' data sheets. Facts the repository does not state carry `[?]`.
What the firmware does was observed black-box: register reads of the running
board, its debug console, and the published image's machine code
(disassembled, marked "from the image's code").

## Hardware

From the main board rev. E1 ("Passport v1": schematic print
`SCH_FD-JL-PCB-MB_E1.PDF`, the netlist for pin numbers, the production BOM
for what is fitted) and camera board C1. That E1 is the board that shipped
as the Founder's Edition is inferred `[?]`: the repository never names it.

| part | wiring | in the model |
|---|---|---|
| STM32H753VIT6, LQFP100 | 8 MHz ceramic resonator; **no LSE** (PC14/PC15 open) | rsemu `stm32h753` |
| Sharp memory LCD, LS018B7DH02 `[?]` (230 x 303) | SPI1: SCLK PA5, SI PA7, SCS PA15 (active high, the inverter U19 not fitted); EXTCOMIN PA8 (TIM1_CH1; EXTMODE tied high); DISP PE15; frontlight enable PB8 (TIM4_CH3) | `sharp.memlcd` on SPI1's bus, selected by the SPI's NSS (black-box: PA15 is AF, `CFG2.SSOE`, `SSIOP`), `bit-order = msb`; frontlight not modelled |
| ATECC608A | single wire on PA0 (4.7 k pull-up); its GPIO drives the red/blue LEDs | `atmel.atecc` (608A) on the `se` SWI link, UART4 its host end (from the image's code: 230.4k 7N1 half-duplex, a 24-bit receiver timeout, the wake a `0x00` at 115.2k); configured and locked as a bootloader leaves it (stand-in, below); its own 1 MHz oscillator, the domain of the model's execution times |
| ADP5587 keypad controller | I2C2 (PB10, PB11), INT PB12, reset PE2 (ANDed with NRST); address 0x34 (data sheet, `-R7`) | `adi.adp5587`; every key a switch from one ADP5587 pin to ground (two `keypad.matrix`, 16 + 2 keys) |
| OVM7690 camera | DCMI: D0-D7 PC6 PC7 PE0 PE1 PE4 PD3 PE5 PE6, PIXCLK PA6, HSYNC PA4, VSYNC PB7; SCCB on I2C1 (PB6, PB9); PWDN PE7; XCLK a 24 MHz oscillator on the camera board | `camera.sensor` (`ovm7690`) on I2C1, the MCU file's DCMI |
| MX25V1635F, 16 Mbit SPI NOR | SPI4: NSS PE11, SCK PE12, MISO PE13, MOSI PE14 | `flash.spinor` on SPI4's wired link, selected by PE11 (black-box: a GPIO, `SSM`) |
| microSD | SDMMC1 (D0-D3 PC8-PC11, CK PC12, CMD PD2); card detect PE3, 10 k pull-up | `sd.card` (a 32 MiB card; the slot starts empty, `Wallet::insert_card`); `cd` on PE3, low with a card (the firmware sees a card so wired) `[?]`; SDMMC1's IDMA on rsemu's `sdmmc1bus` (0.0.31) |
| power | push-button load switch (XC6192) with PWR_SHDN on PB2; 2 x AAA; no PMIC or fuel gauge; PWRMON_V on PC4 (ADC12_INP4) = supply x 47.5k/(22k+47.5k) (R6, R34); PWRMON_I on PC5 (ADC12_INP8) = 5 ohm x load current (R28 50 mohm, U14 x100); ADC reference VREF+ = 2.5 V (MCP1501-25, U20) | the ADC levels: VREF+ 2.5 V, PWRMON_V 2050 mV (3.0 V of cells), PWRMON_I 250 mV (50 mA `[?]`); the load switch is not modelled (PWR_SHDN high leaves the core spinning) |
| avalanche noise source | two channels on PC0/PC1 (ADC), enables PD8-PD10 | not modelled (reads as the ADC's default) |
| light sensor, board revision | PC2_C (ADC3_INP0); revision ladder PC3_C (ADC3_INP1) = 1.4 V ("Rev D1/E1", against the 2.5 V VREF+) | the ladder at 1400 mV; the light sensor mid-scale |

No USB (PA9-PA12 open). SWD on PA13/PA14. The debug console is **USART2**
(PA2/PA3, open on the board): the firmware prints its clock tree, its heap
and Python tracebacks there; `Passport::uart_log` keeps it.

Keys, in catalog order, with the ADP5587 pin each closes to ground: `1` C7,
`2` R6, `3` C6, `4` C9, `5` C4, `6` C5, `7` C2, `8` C3, `9` C1, `0` R0, `up`
R7, `down` R4, `left` R5, `right` R3, `back` C8, `select` R2, `fn` C0,
`power` R1 (through D1; the power key also drives the load switch). The
navigation keys' and the bottom-right key's labels are inferred from their
positions `[?]`.

## Firmware and boot

Releases: GitHub `Foundation-Devices/passport2`, assets
`v<version>-founders-passport.bin` (the catalog pattern
`v*-founders-passport.bin`; `v<version>-passport.bin` is the later
"Passport" / Batch 2 board). Each asset has a GitHub digest.

The image: a 2 KiB header (`SSAP` magic, build time and date, version, code
length, signatures), then the code, linked at `0x08020800`
(`src/firmware/passport.rs` has the layout and how it was established).

**Direct boot (lower fidelity).** No bootloader image is published. The image
is programmed at `0x08020000` and the core starts with VTOR at `0x08020800`,
as if a bootloader had verified and started it. Not done: the signature
check and the bootloader's screens.

**What the bootloader leaves behind: a declared stand-in**
(`src/wallet/passport/provision.rs`, minted by the emulator from a fixed
stream: one emulated unit, nothing copied from a device). The firmware
drives the ATECC608A itself (from the image's code: its own `Read`,
`Write`, `Nonce`, `GenDig`, `MAC`, `CheckMac`, `SHA` and `Counter`, the
Coldcard Mk3 bootloader's SE driver and PIN logic moved into the firmware;
never `Lock` or a configuration write), so it needs:

- the **secrets page** at `0x0801FF00` (the end of the bootloader's sector),
  laid out as the firmware reads it (from the image's code): pairing secret
  (32) at `0x00`, the SE's serial number (9) at `0x20`, a one-time-pad key
  (72) at `0x29`, a hash-cache secret (32) at `0x71`;
- the **secure element configured and locked**, with the pairing secret in
  slot 1. Slots as the firmware uses them (from the image's code): 1
  pairing, 2 PIN stretch key, 3 main PIN, 4 attempt key, 5 last good, 6
  attempt limit, 9 seed (encrypted under 3): the Coldcard Mk3's map, so its
  configuration template is the Mk3's as `../coldcard/hw-reference/
  secure-elements.md` tabulates it, laid out per DS40001977 §2.2. Which
  template Foundation's bootloader really writes is not known `[?]`. A
  blank unit's slot 3 is 32 zero bytes, because the firmware hashes an
  empty PIN to zeros and calls the unit blank when a `CheckMac` of those
  matches; slot 6 starts at 32, what the firmware itself writes for counter
  0 (`(counter + 53) & !31`);
- the LCD's **`DISP` high**: the firmware never configures PE15 (it is still
  in its reset mode, analog, with the UI up) and the net has only a 560 pF
  capacitor to ground on it (C21, J2), so the bootloader must leave it an
  output, high. `BOOT_LEFTOVERS` in `src/wallet/passport.rs` does that by
  bus writes before the first instruction.

**Gone with rsemu 0.0.31: the SE's 1 GHz oscillator
([rsemu#225](https://github.com/rsemu/rsemu/issues/225), fixed).** rsemu's
ATECC model takes each command's data-sheet *maximum* execution time
(`Nonce` 29 ms) and, as the part does, ignores the wire while busy. The
firmware asks for the answer with the transmit flag (`0x88`) right after a
command, then again every 0.42 ms, up to 101 times without a wake in
between, so the command ends in the middle of one of those flags. After a
busy spell the part starts its next byte only on a token that follows an
idle line ([rsemu#214](https://github.com/rsemu/rsemu/issues/214), 0.0.30).
Up to 0.0.30 it stamped each token from the UART with its own last
published tick, not the instant the frame was on the wire, so inside one
flag some tokens landed on the same tick and the next two frames later;
the part took that gap for the idle line, started a byte mid-flag, read
every poll as `0x11` and never answered (`pin_setup_attempt() ERROR: 1`).
wltemu ran the part on an oscillator of its own at 1 GHz meanwhile, so
every command ended before the first poll (and answered at once, faster
than a unit). Since 0.0.31 a token carries its edge's instant on the wire,
so the part is back on its own 1 MHz oscillator with the data sheet's
default watchdog and I/O timeout: a PIN check or a seed read takes the
execution times a unit's does. The four scenarios pass on it (below; each
a few seconds of virtual time longer than with the stop-gap).

**Gone with rsemu 0.0.31: SDMMC1's IDMA bus
([rsemu#230](https://github.com/rsemu/rsemu/issues/230)).** `stm32h753`
now gives `sdmmc1` its own bus (`sdmmc1bus`, RM0433 §55.3: the IDMA is a
bus master on the D1 matrix), so the board's edit adding `space = mem` is
gone. Confirmed on 0.0.31 by the microSD scenarios: onboarding's backup
written to a blank card and `sign-psbt.wlt`'s PSBT read and the signed one
written back (2026-12-10).

## Status

v2.4.0 on rsemu 0.0.31 (the Cortex-M7's double-precision FPU,
[rsemu#187](https://github.com/rsemu/rsemu/issues/187), fixed: the
`vadd.f64` that stopped 0.0.28 runs since 0.0.29): the board init prints its clocks on
USART2 (480/480/240/120/120 MHz), MicroPython starts `main.py`, reads its
SPI NOR, probes the keypad controller and prints its banner; the SE
answers (pair unlock by `CheckMac`, `MAC`/`GenDig` checks, encrypted reads
of slots 5 and 6, `Counter`) and the firmware finds a blank unit
(`pin_setup_attempt() ERROR: 3 (BLANK PIN!): result = 1` is its "blank PIN"
notice, not a failure). Its battery check reads the supply monitor; before
the ADC levels above it read mid-scale as a flat battery and the firmware
powered itself off (PWR_SHDN on PB2) 2.4 s in. LVGL then flushes its first
full frame (303 lines through SPI1, `0x80` and the line address in each
line's header) and the UI waits for input.

**The panel draws** since rsemu 0.0.30
([rsemu#213](https://github.com/rsemu/rsemu/issues/213), fixed). The
firmware addresses the panel's lines from 0 (from the image's code and
the line buffer at `0x2403025C`: line *n* goes out with address *n*, 0 to
302); the LS018B7DH02's gate lines are numbered 1 to 303 (LD-29604B Table
6-4-1), and 0.0.30's `sharp.memlcd` skips a line whose address names none
(it costs its data period) instead of ending the frame. The board keeps the
data sheet's numbering (no `first-address = 0`): the firmware's line *n*
lands on row *n* - 1, its line 0 is dropped and the bottom row is never
written, as on glass numbered as the table says. A one-row shift of a
frame whose top and bottom rows are background does not show; whether the
part really is an LS018B7DH02 is still open (below). The first screen,
"Welcome to Passport", is up 1.65 s after power-on.

**Speed: about x0.14 to x0.2 of real time** on the interpreter, about
the same on the JIT (measured 2026-12-14 on rsemu-core 0.2.7 and
rsemu-dev-stm32 0.3.3, x86-64 Linux, a 64-thread host shared with a
three-job matrix). 2 s of virtual time from power-on (`wltemu run
passport-founders v2.4.0 2000`) take 14.3 s on `--engine interp` and
12.8 s on `--engine jit`; the six scenarios below, one matrix per engine
(`--versions 2.4.0 --jobs 1`, a fresh prefix cache each), take:

| scenario | virtual | interp | jit |
|---|---|---|---|
| `restore.wlt` (from power-on) | 106.3 s | 599 s | 570 s |
| `passphrase.wlt` (from `passport-abandon`) | 109.8 s | 108 s | 113 s |
| `onboarding.wlt` (from `passport-seed-menu`) | 88.2 s | 288 s | 276 s |
| `sign-psbt.wlt` (from `passport-abandon`) | 106.1 s | 92 s | 88 s |
| `sign-qr-single.wlt` (from `passport-abandon`) | 109.2 s | 111 s | 106 s |
| `sign-qr.wlt` (from `passport-abandon`) | 114.1 s | 138 s | 138 s |
| all six | | 1336 s | 1291 s |

Both engines end every scenario on the same virtual time and final state
hash. The JIT is no longer slower than the interpreter, but it gains only
3 to 10 %: the core is not where the time goes. History: 0.0.29 ran at
about x0.01 (the firmware leaves TIM3 running PWM with its interrupts off,
and every compare match ended a scheduler round); 0.0.30 let a timer that
moves only its own registers end no round (about x0.07 to x0.12, the
restore in 13 min); the rest of
[rsemu#219](https://github.com/rsemu/rsemu/issues/219), the SPI NOR on
SPI4's wired link ending about 12 000 rounds per virtual ms, closed in the
0.2 crates (below). wltemu's default engine stays the interpreter, as for
every wallet; nothing in wltemu was chosen or worked around for #219.

### Scenarios

`scenarios/passport/` drives v2.4.0 from a blank unit on its keypad, reads
its screens with a font learned from the board's own frames
(`passport-founders.glyphs`, kept out of the repository: `wltemu glyphs
learn`, as docs/automation.md says), and checks what the device derives
with wltemu's btc steps (outscript), never with Foundation's software.

| scenario | what it does | checks | result (rsemu 0.0.32, 2026-12-10; all six pass again on the 0.2 crates, both engines, 2026-12-14: *Speed* above) |
|---|---|---|---|
| `setup.inc` | welcome, Manual Setup, Terms of Use, PIN 123456 set twice (stored by the ATECC608A), firmware update declined; `checkpoint passport-seed-menu` | the screens' texts | shared prefix |
| `abandon.inc` | Import Seed -> Save Seed -> 12 Words; each word typed as its phone-keypad digits (abandon 2226366, about 22688) and the first match read before it is picked; the repeat-words warning; the first backup skipped; `checkpoint passport-abandon` | the match list | shared prefix |
| `restore.wlt` | `abandon.inc`, then Settings -> Device -> About and Account Tools -> Explore Addresses -> Segwit -> Receive | master fingerprint 73C5DA0A; the first receive address read as text and from its QR code, both the words' m/84'/0'/0'/0/0 | **PASSED**, 106 s virtual, 11 min from an early prefix state |
| `passphrase.wlt` | `abandon.inc`, More -> Enter Passphrase, `TREZOR` multi-tap in capitals (8, 777, 33, 9999, 666, 777) | the fingerprint the device shows (B4E3F5ED) is the words' with passphrase TREZOR; the passphrase wallet's first address (text and QR) | **PASSED**, 110 s virtual, 2.2 min from `passport-abandon` |
| `onboarding.wlt` | a blank card in, Create New Seed -> 12 Words; the 20-digit Backup Code read off the screen and typed back for its quiz; the backup written to `/sd/backups/<fingerprint>-backup-001.7z`; the 12 words viewed and read | a valid BIP-39 mnemonic; the backup on the card; the About fingerprint and the first address (text and QR) derived from the words read | **PASSED**, 88 s virtual, 5.8 min from `passport-seed-menu` |
| `sign-psbt.wlt` | `abandon.inc`, a card with `unsigned.psbt`, Sign with microSD; the device verifies the change, shows output, change and fee, signs, writes `unsigned-signed-001.psbt` (Base64, as it came) | the amounts and the destination read off the review; the signed PSBT finalized and extracted, its input verified under Bitcoin Core's script rules, the outputs paid | **PASSED**, 106 s virtual, 2.0 min from `passport-abandon` |
| `sign-qr-single.wlt` | `abandon.inc`, Sign with QR Code: `unsigned.psbt` as one `crypto-psbt` UR (757 characters, QR version 18), held close (`camera qr-close`) | as `sign-qr.wlt` | **PASSED**, 109 s virtual, 12 min from power-on (the prefixes made on the way) |
| `sign-qr.wlt` | `abandon.inc`, Sign with QR Code: `unsigned.psbt` as 13 animated `crypto-psbt` UR parts (fragments of at most 30 bytes) in front of the camera; the review read and confirmed as from the card; the signed PSBT read off the screen as the device animates it | the same as `sign-psbt.wlt`, on the PSBT read from the screen | **PASSED**, 114 s virtual, 13 min from power-on (the prefixes made on the way) |

Notes from driving it:

- A page takes a key only once its slide-in is over, so the scenarios
  press with `keytime 100ms 200ms settle 400ms` and settle before reading
  numbers; digits for the word entry, the passphrase and the Backup Code
  are typed without the settle.
- The title bar sits on a dithered background, which the glyph reader
  cannot binarise; text is read in the card (region `14 46 202 210`), its
  black heading bar (`20 52 190 18`) and, on menu pages framed by the
  scroll bar, `40 46 165 210`. A selected menu entry is a rounded bar,
  which the reader does not take for a highlight bar (its corners have no
  ink), so the scenarios wait for an entry that is not selected.
- The font reads capital I as l (identical bitmaps: "PlN").
- On top-level pages (Account, Settings, More) the back key is the power
  key: Settings is left with `right`.
- **Signing over QR** (`sign-qr.wlt`, since 2026-12-10). Sign with QR
  Code scans the PSBT as an animated `crypto-psbt` UR (`qrparts`,
  outscript's encoder; fragments of at most 30 bytes, 13 parts, each held
  up for 400 ms), shows the same review as from the card, and after
  "Sign transaction?" animates the signed PSBT as a UR, which the
  scenario reads off the screen (`capture SIGNED qr parts`).

  Until then every animated code failed: "Fountain decoding error: Part
  declares 13 fragments, this decoder supports at most 0" (the count for
  any fragment size), and parts of more than 54 bytes "The fragment size
  (66 bytes) is too big for the decoder". **The cause: memory the
  firmware never initialises, which the emulator gave as zeros.** Found
  black-box (2026-12-10) by a scratch probe outside the tree (a `b .`
  written by debugger over an instruction, the registers and memory read
  where the core stops), from the image's code:
  - the UR decoder is a static at `0x20006800` in **DTCM**, its fountain
    decoder at `+0x288`. The reset handler copies `.data` (load image at
    `0x081AF560`, the image's last 20 KiB) into AXI SRAM at `0x24000000`
    and zeroes `.bss` up to `0x240332C0`, and nothing else: the image
    holds no load image for the DTCM, and the decoder is never
    constructed at run time, only cleared (`decoder_clear`), which resets
    its counters, part queue and bitmap but leaves four words alone;
  - those words are limits the decoder checks every part against: at
    fountain `+0xBC94` the longest message (a part's fragments times its
    fragment length must fit, and the UR layer allows a part of 54 bytes
    plus it), at `+0xBC98` the most fragments (clamped to 128), at
    `+0xBCA0` the part queue's limit. All read 0 in rsemu, which
    zero-fills RAM; on a unit they hold whatever the SRAM held (SRAM has
    no defined power-on content; RM0433 gives the SRAMs no reset value),
    and the bootloader runs first. With the words given non-zero values by
    the probe, the device took the 19 parts of 20 bytes and went to the
    review.

  So the board gives the H753's SRAMs (ITCM, DTCM, AXI SRAM, SRAM1-3,
  SRAM4) a power-on pattern instead of zeros. Until rsemu 0.2 that was a
  **STOP-GAP** (a fixed SplitMix64 stream written by debugger before the
  first instruction) for
  [rsemu#243](https://github.com/rsemu/rsemu/issues/243); since the 0.2
  crates it is rsemu's own: the board turns on `power-on = "pattern"` on
  each of the seven `ram` objects (a board edit, `src/wallet/passport.rs`),
  a SplitMix64 stream seeded from the board's `seed` and the object's
  path, refilled at every power-on and never at a warm reset. Not a
  shortcut around the firmware: the firmware reads the words as it does
  on a unit, and what it finds there is as undefined as a unit's. The
  backup SRAM keeps zeros [?]. Not modelled: the RAMECC flags a read of
  never-written ECC RAM can raise. The other four scenarios pass with the
  pattern as they did without.

- **A single dense code** (`sign-qr-single.wlt`, since 2026-12-10): the
  whole PSBT as one `crypto-psbt` UR (757 characters, a version 18 code at
  level M, 89 x 89 modules). Held at `camera qr`'s distance it showed
  whole in the viewfinder for 15 s and nothing was decoded. **The cause:
  how the scene reaches the frame, in rsemu's sensor model**
  ([rsemu#245](https://github.com/rsemu/rsemu/issues/245), filed
  2026-12-10). Found black-box with pictures put in front of the lens
  from a save state at "Scanning" (`camera <file.png>`):
  - v2.4.0 sets the OVM7690's scaler to a **576 x 480 input** (from the
    image's code: its sensor init table writes `0xC8:0xC9` = 576,
    `0xCA:0xCB` = 480, `0xCC:0xCD` = 396, `0xCE:0xCF` = 330), so the
    frame is the array's central 576 columns scaled by 0.6875 both ways.
    rsemu's `ovm7690` decodes only the output size and stretches the
    whole 4:3 scene into 396 x 330 (0.62 across, 0.69 down): a wider,
    squeezed field;
  - and it **scales by nearest neighbour**: the code's 4-pixel modules
    (`camera qr` draws them in 640 x 480) land as an irregular mix of 2-
    and 3-pixel columns and rows (2.5 to 2.75 a module), which the device
    does not read, with the window cropped or not;
  - the same code drawn on the frame directly with 2- or 3-pixel modules
    is read in under 3.5 s, and so is a picture box-filtered down to 396 x
    330 first. Averaged by area instead (grey edge pixels, as optics
    would give), it is not read even at 3.4 pixels a module, and
    thresholded back to black and white it is: v2.4.0's decoder wants
    clean edges, at least on a picture this fine.

  So the board cropped the scene to the scaler's input window before the
  model saw it (`scaler_window`, a **STOP-GAP** for rsemu#245; gone on the
  rsemu 0.2 crates, whose `ovm7690` decodes the scaler's input size as a
  centred window `[?]` of the array, and averages by area instead of nearest neighbour), and the scenario
  holds the code as a person holds a dense one, close enough to fill the
  viewfinder: `camera qr-close` draws the code and its quiet zone across
  the field's height, 3.4 pixels a module on the frame. Read at once (the
  review 3.5 s after the code is shown), signed, and the signed PSBT read back off the screen
  as an animated UR. At `camera qr`'s distance it is still not read: on
  rsemu 0.0.32 (2.75 pixels, nearest neighbour), and on 0.0.33 with the
  window and area averaging rsemu 0.2 also has (2026-12-13: the whole code
  in the viewfinder for 30 s, nothing decoded). Whether a unit's camera
  reads it there is open (below). The
  animated `sign-qr.wlt` passes with the crop as before (114 s virtual).
  On the 0.2 crates (2026-12-13), rsemu's window and averaging and the
  `power-on = "pattern"` SRAMs in place of both stop-gaps:
  `sign-qr.wlt` passes at 114,070 ms virtual, `sign-qr-single.wlt` at
  109,180 ms.

Verified by `tests/passport.rs` (synthetic image in CI; a release with
`WLTEMU_PASSPORT_BIN`, which prints the UART log, the entropy counts and
the interrupt state, and takes `WLTEMU_PASSPORT_STATE`, `_SAVE`, `_KEYS`
and `_FRAMES` for bring-up), the provisioning's unit tests, and
`tests/save_state.rs` (section `passport-founders/1`). The SE traffic was
read with a decoder on the wire (a local bring-up patch, not committed).

### rsemu issues filed

1. [rsemu#213](https://github.com/rsemu/rsemu/issues/213) (fixed in 0.0.30) **`sharp.memlcd`: LS018B7DH02 line addresses.** Foundation Passport
   v2.4.0 (a shipping LS018B7DH02 product) writes its 303 lines with
   addresses 0 to 302 in the 9-bit field after the four dummy bits; the
   model accepts 1..=303 (`State::address`) and ends the frame at address
   0, so nothing it sends lands. Check LD-29604B Table 6-4-1 for the
   part's address range; and either way, a line whose address is out of
   range should probably cost its data period and go on to the next
   header (as the glass would clock it), not end the frame.
2. [rsemu#214](https://github.com/rsemu/rsemu/issues/214) (fixed in 0.0.30) **`atmel.atecc` (SWI): a host that polls with the transmit flag while a
   command runs loses byte alignment.** The Passport firmware sends `0x88`
   every 0.42 ms after a command, up to 101 times, with no wake between.
   With the maximum execution times the command ends mid-flag, the part
   assembles the flag's remaining tokens as the start of a byte and stays
   misaligned (every poll after it is a different flag value), so it never
   answers. Either typical execution times (a 608A answers a `Nonce` well
   inside one flag) or a resync rule (what the silicon does when it comes
   out of busy in the middle of a host byte) would fix it; wltemu clocks
   the part at 1 GHz meanwhile.

3. [rsemu#225](https://github.com/rsemu/rsemu/issues/225) (fixed in 0.0.31) **`atmel.atecc` (SWI): tokens from a UART host are stamped with the
   part's last published tick, so the #214 resync fires mid-flag.** The
   tokens of one flag arrive 39, 39, 0, 78 µs apart in the part's ticks;
   after a busy spell the part starts a byte on the fourth token of a
   transmit flag and reads every poll as `0x11`. Syncing the part in
   `SwiSlave::token` before stamping fixes it (checked with a local patch:
   the firmware then reaches its blank-unit path with the part on its own
   1 MHz clock). Fixed in 0.0.31 (a link token carries its edge's
   instant); the 1 GHz stop-gap is gone.

4. [rsemu#243](https://github.com/rsemu/rsemu/issues/243) (open, filed
   2026-12-10) **RAM power-on content: rsemu zero-fills the SRAMs,
   silicon's are indeterminate.** v2.4.0's UR decoder reads limits from a
   DTCM static it never initialises; zero-filled, no animated QR code is
   taken. Asked for a seeded power-on pattern per RAM region. rsemu-core
   0.2 has it, opt-in (`power-on = "pattern"` on a `ram` object; the H7
   machines stay zero-filled by default, so the issue is open), and the
   board turns it on: the stop-gap is gone (*Signing over QR*).
5. [rsemu#245](https://github.com/rsemu/rsemu/issues/245) (closed
   2026-12-10, in the 0.2 crates) **`ovm7690` ignored the scaler's input
   size, and scenes were scaled by nearest neighbour.** v2.4.0's 576 x 480
   -> 396 x 330 scaler came out as the whole 4:3 scene squeezed into the
   frame, and a dense code's modules landed unevenly. `rsemu-dev-periph`
   0.2 takes the window (centred) and averages by area; the board's crop
   (STOP-GAP, *Signing over QR*) is gone.

### Upstream: [rsemu#219](https://github.com/rsemu/rsemu/issues/219) (closed)

**Scheduler overhead dominated the STM32H753 board, so `jit-host` could
not pay.** Filed on rsemu 0.0.29: 2 s of virtual time from power-on took
234 s on `engine = "interp"` and 252 s on `engine = "jit-host"` (aarch64
macOS; identical final state), about 70 % of it in the scheduler's round
handling (`run_quantum_bounded`, `visit_lazy`, `turn_line`, ...) with
`Exec::execute_one` at 97 of ~3 000 samples: rounds of a few core cycles,
on each of which the translated engine paid its entry. 0.0.30 let TIM3's
PWM end no round; rsemu-dev-stm32 69c5fa0 and 62853e7 then had SPI4's
wired link to the NOR end about 94 % fewer rounds, and rsemu-core 72fde6c
cut the scheduler's work per round, all in the locked releases
(rsemu-core 0.2.7, rsemu-dev-stm32 0.3.3). Measured here on those
(*Speed* above): 2 s from power-on in 14.3 s (interp) and 12.8 s (jit),
x86-64 Linux; the JIT a little faster on every scenario but one, never
by much.

## Open questions

- The LCD part (LS018B7DH02 fits the pinout, the 5 V supply and the
  firmware's 9-bit addresses) and which board revision shipped as the
  Founder's Edition (the revision ladder the firmware reads is set to
  D1/E1's 1.4 V).
- The SE configuration Foundation's bootloader writes (the Mk3 template is
  assumed), what else it leaves in the secrets page, and the GPIO mode
  that drives the LEDs.
- The load current on PWRMON_I.
- Key positions on the keypad. What each pin means is settled by the
  image's own key table (from the image's code, `0x081792DC`; *Passport
  (Batch 2)*, Keys): the labels are right, `fn` is the firmware's `#` and
  `power` its backspace.
- Card-detect polarity (low with a card is what the firmware accepts).
- What a unit's DTCM holds where v2.4.0's UR decoder keeps its limits
  (fountain decoder `+0xBC94`, `+0xBC98`, `+0xBCA0`, never written by the
  firmware: *Signing over QR*): power-on noise, or what Foundation's
  bootloader leaves there. The board gives rsemu's seeded pattern
  (rsemu#243).
- Whether a unit reads a single dense code (a whole PSBT as one UR part,
  version 18) held so it fills only 81 % of the viewfinder's height (2.75
  pixels a module): the board does not, with nearest-neighbour scaling
  (rsemu 0.0.32) or area averaging (0.0.33, as 0.2); held to fill it, it
  does (*Signing over QR*). And where the OV7690's scaler window sits in
  the array: rsemu centres it, and it is not observable from the
  registers. v2.4.0 writes the readout window `0x17`-`0x1A` = `0x69`,
  `0xA4`, `0x0C`, `0xF6` (the whole array and its margin, 656 x 492, on
  the OmniVision parts that name them `HSTART`/`HSIZE`/`VSTART`/`VSIZE`),
  which rsemu stores and reads back only; no document available places the
  scaler's 576 x 480 input inside that readout.

## Passport (Batch 2)

Catalog id `passport-batch2`: the Passport Foundation sold from 2022 on (its
second production batch; Foundation's own name is plain "Passport"),
`v<version>-passport.bin` in the same `Foundation-Devices/passport2`
releases (catalog pattern `v*-passport.bin!-founders-`).

### Provenance

The hardware is Foundation's repository for this board,
`Foundation-Devices/passport2-hardware` (CERN-OHL-S v2): main board
`FD-KL-ASM-SUB-PCBA-MAIN` rev. A5 (schematic print
`SCH_FD-KL-ASM-SUB-PCB-MAIN_A5.PDF`, the A5 production BOM, `CHANGES.txt`),
and the ODB++ netlist, which was published at A3 (A4 and A5 change part
values, DNIs and one switch, not nets). Pin numbers from the netlist, named
by the STM32H753xI datasheet's LQFP100 pinout: the same reading gives every
pin of the Founder's board that the firmware confirmed (PA0 the SE, PA15 the
LCD select, PE15, PE11-PE14, PB10-PB12, PC3-PC5). The firmware was studied
as for the Founder's: running it, and the published images' machine code
("from the image's code"). The firmware's source is never read.

### What differs from the Founder's board

| | Founder's Edition (E1) | Batch 2 (A5) |
|---|---|---|
| display | Sharp memory LCD, 230 x 303 mono, SPI1 with hardware NSS | 2" IPS TFT, 240 x 320, 5-6-5 colour, 22-pin FPC: SPI1 (SCLK PA5, SI PA7), `LCD_SCS` PA15, `LCD_D/C` PE15, `LCD_RESET` PA8, `LCD_TE` PB5; write only. Backlight: `BKLED_EN` PB8 to a BCR421 linear LED driver, +5V0 anode. Controller: not named by the repository; the firmware drives it with MIPI DCS `CASET`/`RASET`/`RAMWR` and the stand-in's ST7789 set-up gives the right picture: an ST7789-class part `[?]` |
| touch | none | none |
| keypad | ADP5587 at 0x34, 18 keys as GPIs | the same part and address (the firmware probes 0x34, "rev A", then 0x30, "rev B"; from the image's code), its pins wired differently (below) |
| SPI NOR | MX25V1635F, 2 MiB | Winbond W25Q64JV, 8 MiB (same SPI4 pins) |
| camera | OVM7690 on a camera board, XCLK from its own oscillator | OVM7690 on the main board, same DCMI pins, XVCLK from the MCU (PB1) |
| secure element | ATECC608A UDFN on PA0 | ATECC608A SOIC-8 (U5; the UDFN footprint U10 not fitted), same wire |
| power | 2 x AAA, push-button load switch, supply monitor on the ADC | Li-ion cell (3-pin battery contacts), BQ25050 charger from USB-C (`CHG_CTRL` PB15, `CHG_STAT_B` PE8), BQ27520-G4 fuel gauge on I2C2 at 0x55 (`CHG_SOC_INT` PE10, `CHG_BAT_LOW` PE9), ADP2503 buck-boost to 2.8 V, TPS61253 boost to 5 V; a side power button (SW19) to the load switch and to PB0, `PWR_SHDN` PD14 |
| USB | none | USB-C for power only: CC resistors, VBUS; D+/D- not connected (PA11/PA12 open) |
| EEPROM | none | CAT24C04 (4 Kbit) on I2C2 |
| board revision | resistor ladder on PC3_C (ADC) | three straps, `BRDREV0-2` on PD11-PD13: each a 10 k pull-down fitted and its pull-up not, so revision 0 |
| light sensor | PC2_C | none |
| LSE | none | footprint X1, not fitted (A4) |
| debug | USART2 on pads | USART2 (PA2/PA3), JTAG/SWD and RTC lines on J4, not fitted |

Keys. The netlist names the key nets `KBD_K0`-`K17` on both boards, on the
same switch designators, but they are not the same keys: the firmware's own
key table settles it. From the image's code, each edition's image has a
table of 18 pairs (an ADP5587 GPI event code, 97-114 for R0-R7, C0-C9, and
the LVGL key or character it gives): Batch 2 v2.4.0 at `0x08199510`, the
Founder's v2.4.0 at `0x081792DC`. The Founder's table confirms that board's
labels (its `fn` is the firmware's `#` and its `power` the firmware's
backspace); the Batch 2 board gives each pin the label of the Founder's key
the firmware makes of it: `1` C8, `2` C1, `3` R5, `4` C5, `5` C4, `6` R4, `7`
C6, `8` C3, `9` R1, `0` R2, `up` R0, `down` C0, `left` C9, `right` R7, `back`
C7 (ESC), `select` R6 (ENTER), `fn` R3 (`#`), `power` C2 (backspace). Where
each sits on the keypad is not taken from the board here `[?]`.

### Firmware and boot

Black-box, from the images:

- **Magic.** A Batch 2 image starts `PASS`, a Founder's `SSAP`: every
  published `-passport.bin` (v2.0.1 to v2.4.0) and every
  `-founders-passport.bin`. The magic picks the board (`fw::Edition`); an
  image runs only on its own.
- **Link address.** 128 KiB higher than the Founder's: the header at
  `0x08040000`, the vector table at `0x08040800` (11 938 of the code's words
  land on a NUL-preceded string with that base, at most 5 357 with any other;
  the reset vector `0x08083EED` starts a function only there), so the
  bootloader has 256 KiB.
- **Secrets page** at `0x0803FF00` (from the image's code: the reads at
  `0x0803FF00`, `+0x20`, `+0x29`, `+0x71` where the Founder's has
  `0x0801FF00`), the same layout; the provisioning (`provision.rs`) is
  shared.
- **The LCD is the bootloader's.** v2.4.0's LCD driver (from the image's
  code, around `0x08086DF4`): its `init` only calls `HAL_SPI_Init` for SPI1
  (master, software NSS, 8-bit frames); drawing sets a window with `CASET`
  `2Ah`, `RASET` `2Bh` and streams `RAMWR` `2Ch` pixels, 5-6-5 high byte
  first, with `LCD_SCS` and `LCD_D/C` switched through their pin objects'
  `BSRR`. Nothing sends `SLPOUT`, `COLMOD` or `DISPON`, and nothing sets the
  modes of PA8, PA15, PE15 or PB8 (still their reset modes with the UI up,
  from a run). So the bootloader must leave the controller awake and set
  up, and the pins outputs, after drawing its own screens.

**Bootloader stand-in (declared, `src/wallet/passport/stub.rs`).** As no
bootloader is published, the board puts a table walker of its own at
`0x08000000`, assembled from the source in that file: it sets the clocks
and pins (PA8 and PA15 high, PE15, PB8 high: the backlight on), sends the
controller `SLPOUT`, `COLMOD 55h`, `MADCTL 00h` `[?]`, `INVON` `[?]` and
`DISPON` down SPI1 (ST7789VW §9.1), turns SPI1 off again, sets VTOR, the
stack pointer and jumps to the firmware. `INVON` is what IPS glass needs for
true colours (the board's `glass = "normally-black"`); the welcome screen's
colours agree. What Foundation's bootloader sends besides (gamma, porches,
power settings, `TEON`) is not known and does not change the picture in
the model. The rest of the boot is the Founder's: direct, no signature check,
the SE configured and locked as a bootloader leaves it, the SRAMs with
rsemu's power-on pattern.

**The fuel gauge: a declared STOP-GAP** for
[rsemu#277](https://github.com/rsemu/rsemu/issues/277)
(`src/wallet/passport/gauge.rs`, class `passport.bq27520`, the board's
`gauge`). The firmware reads the BQ27520-G4 (from the image's code: its
driver around `0x08083FF8`, `HAL_I2C_Mem_Read`/`Mem_Write` at 0xAA with a
one-byte register address): `Control(DEVICE_TYPE)` against 0x0520,
`Control(CONTROL_STATUS)` for `SS` and then `Control(SEALED)` when it is
clear, `Temperature()`, `Voltage()` (taken when at most 6000 mV),
`Flags()` for `BAT_DET`, the capacities (0x0C, 0x0E, 0x10, 0x12),
`DesignCapacity()` 0x2E, `StateOfCharge()` (taken when at most 100) and
`OperationConfiguration()` 0x2C; MicroPython's `fuelgauge` module
(`read_soc`, `read_volt`, `read_temp`, `read_remaining_capacity`,
`read_full_charge_capacity`, `read_time_to_empty`,
`is_battery_detected`) is the firmware's way to them. With nothing at
0x55 every read failed and the indicator showed a full battery; the
stop-gap answers the standard commands of SLUSB09 from one fixed battery
the board file sets (80 %, 3900 mV, -60 mA, 25 C, 1000 mAh design: all
`[?]`, what a unit's cell reads is not known), and the indicator now shows
four fifths. Not modelled: Impedance Track (the charge never moves), data
flash, the other `Control()` subcommands (answer 0), the `SOC_INT` and
`BAT_LOW` outputs, charging.

**Not modelled.** The EEPROM
([rsemu#278](https://github.com/rsemu/rsemu/issues/278)): v2.4.0 does not
address it (no 0xA0/0xA2 transfer in the image's code). The charger and its
status lines, the backlight's brightness, the side power button (PB0) and
`PWR_SHDN`, the noise source, the camera's clock (rsemu's sensor keeps its
own).

### Status (Batch 2)

v2.4.0 on the rsemu 0.2 crates (rsemu-core 0.2.7, rsemu-dev-stm32 0.3.3):
the board init prints its clocks on USART2 (480/480/240/120/120 MHz), the
keypad controller is found ("keypad: using rev A keypad controller
address"), the SE answers and the unit is blank (`pin_setup_attempt()
ERROR: 3 (BLANK PIN!)`), and "Welcome to Passport" is up in colour about
2.1 s after power-on. The keys the scenarios use (the digits, the
navigation keys, `select`, `back`) do what their labels say. All six of the
Founder's scenarios pass on it (*Scenarios (Batch 2)*), the camera ones
included, and the fuel gauge answers through its stop-gap.

rsemu issues this board has filed: [rsemu#277](https://github.com/rsemu/rsemu/issues/277)
(BQ27520-G4; the stop-gap above meanwhile),
[rsemu#278](https://github.com/rsemu/rsemu/issues/278) (CAT24C04; no
release found using it), [rsemu#294](https://github.com/rsemu/rsemu/issues/294)
(`SYST_CSR.COUNTFLAG` never seen by thread code when the SysTick handler
reads it: v2.0.1 to v2.0.3 hang) and
[rsemu#295](https://github.com/rsemu/rsemu/issues/295) (the ST7789's
wired SPI link costs a scheduler round per edge: *Speed* below).

**Speed: about x0.09 of real time** (2026-12-15, interpreter, the same
shared host): 9.4 s of virtual time from power-on took 101 s; the import
of "abandon x11 about" from the seed menu (97 s virtual) 1136 s. Where the
time goes, profiled with `valgrind --tool=callgrind` (host instructions,
which do not depend on the host's load; 600 ms of virtual time from a save
state at the welcome screen, one key press, so one page slide-in down
SPI1): 196.9 G host instructions on the board as it is, 112.8 G with
SPI1 put on its transactional bus instead (an experiment outside the tree,
the same end state). So **43 % is the LCD's wired SPI link**: rsemu's
`sitronix.st77xx` is not a frame-level part, so `stm32.spi-h7` gives every
`SCK` edge of a 153 600-byte frame its own scheduler round (2.2 M rounds
against 158 k, about 41 k host instructions each). The link stays wired,
because the panel's select is a GPIO (PA15) that a transactional bus would
not see; filed as
[rsemu#295](https://github.com/rsemu/rsemu/issues/295) with the numbers.
Of the rest, 47 G is the core's per-step prologue (exception arbitration on
every instruction: its fast path is never kept on this board), noted in the
same issue. Wall clock on this shared host was too noisy to show it: a
12.8 s scenario took 159 s and 160 s on the two links run one after the
other, and 6 s from power-on anywhere from 34 s to 88 s.

### Scenarios (Batch 2)

`scenarios/passport-batch2/` runs the Founder's flows on this board, from a
blank unit, with the same checks (wltemu's btc steps, never Foundation's
software): `setup.inc` (checkpoint `passport-batch2-seed-menu`),
`abandon.inc` (`passport-batch2-abandon`), `about.inc`, `address.inc`, and the
scenarios:

| scenario | checks | result (v2.4.0, 2026-12-15) |
|---|---|---|
| `restore.wlt` | the About fingerprint 73C5DA0A; the first receive address as text and from its QR code | **PASSED** (104.6 s virtual, 6 min from `passport-batch2-abandon`) |
| `sign-psbt.wlt` | the review's destination and amounts; the signed PSBT from the card finalized and verified, the outputs paid | **PASSED** (104.3 s virtual, 5.5 min from `passport-batch2-abandon`; txid 68dffdb4...) |
| `onboarding.wlt` | the Backup Code read and typed back, the backup on the card, the 12 words valid BIP-39 and their fingerprint (C93CE884 on this unit) and first address the device's, text and QR | **PASSED** (81.6 s virtual, 14 min from `passport-batch2-seed-menu`) |
| `passphrase.wlt` | More -> Enter Passphrase, `TREZOR` multi-tap; the fingerprint the device shows (B4E3F5ED) is the words' with that passphrase; the passphrase wallet's first address, text and QR | **PASSED** (108.0 s virtual, 6.3 min from `passport-batch2-abandon`) |
| `sign-qr.wlt` | Sign with QR Code: `unsigned.psbt` as 13 animated `crypto-psbt` UR parts in front of the camera; the review read as `sign-psbt.wlt` reads it; the signed PSBT read off the screen as the device animates it, finalized and verified | **PASSED** (107.8 s virtual, 8.1 min from `passport-batch2-abandon`; txid 68dffdb4...) |
| `sign-qr-single.wlt` | the same with the whole PSBT as one dense UR held close (`camera qr-close`) | **PASSED** (102.8 s virtual, 6.1 min from `passport-batch2-abandon`) |

Reading the screen: `passport-batch2.glyphs` is learned from this board's
frames (out of the repository, as every font). Text is grey on white in the
card (`10 55 220 235`); the grey title strip over a card (`Seed Format`,
`Backup Code`) is read in `40 60 160 25`, clear of its icons; a selected
entry is white on a cyan bar and is read inside the bar (`24 142 192 20` for
the word entry's first match, `50 106 170 22` for the card's file), where
the reader takes cyan for the background. Addresses come in groups of four
drawn alternately black and grey; the black face is bolder and kerned, so
its letters touch and the font says `overlap 1`. The scenario regions skip
the About page's scroll bar (`12 70 202 220`). The passphrase entry's title
is on the grey strip too (`40 60 160 25`), and the fingerprint it shows is
read in `10 230 220 24`.

The camera path is the Founder's: the OVM7690 on the same DCMI pins, rsemu's
sensor on its own clock (the board's `XVCLK` from PB1 is not modelled), and
both QR scenarios pass as they do there.

`setup.inc` stops with a `fail` that names the Security Check when a
release asks for it after the Terms of Use (*Across releases (Batch 2)*),
instead of timing out on the PIN page.

### Across releases (Batch 2)

`wltemu matrix --scenario restore.wlt,sign-psbt.wlt,onboarding.wlt,passphrase.wlt,sign-qr.wlt,sign-qr-single.wlt
--versions all --jobs 2` in `scenarios/passport-batch2` (2026-12-15,
rsemu-core 0.2.7, rsemu-dev-stm32 0.3.3, with the fuel gauge stop-gap): 22
published Batch 2 images, v2.0.1 to v2.4.0 (those before v2.3.8 without a
GitHub digest, first-seen SHA-256 pinned).

| releases | restore | sign-psbt | onboarding | passphrase | sign-qr | sign-qr-single | where the others stop |
|---|---|---|---|---|---|---|---|
| v2.4.0, v2.4.0-beta-7 | **pass** (104.6 s virtual) | **pass** (104.3 s) | **pass** (81.7 s) | **pass** (108.0 s) | **pass** (107.8 s) | **pass** (102.8 s) | — |
| v2.0.4-beta, 2.0.4, 2.0.6, 2.0.7, 2.1.1, 2.1.2, 2.2.0-beta-13, 2.2.0, 2.3.0-beta-10, 2.3.0, 2.3.1, 2.3.2-beta-12, 2.3.5, 2.3.8, 2.3.9, 2.3.10, 2.3.11 (17) | fail | fail | fail | fail | fail | fail | the supply-chain Security Check after the Terms of Use (`setup.inc`'s `fail`) |
| v2.0.1, 2.0.2, 2.0.3 | fail | fail | fail | fail | fail | fail | no screen: a delay that never ends, [rsemu#294](https://github.com/rsemu/rsemu/issues/294) |

**12 of 132** (the earlier matrix, three scenarios: 6 of 66). The two
v2.4.0 releases end every scenario within 110 ms of virtual time of each
other, on the same final screen hash where checked (restore, onboarding),
and their onboarding makes the same 12 words (fingerprint C93CE884; the
emulator's entropy is seeded). 10 787 s for the matrix on the shared host:
restore 1305 s from power-on (making the prefix states), then from them
sign-psbt 195 to 266 s, passphrase 300 to 403 s, onboarding 613 to 769 s,
sign-qr-single 274 s and sign-qr 473 to 485 s; each failing run 1 to 2 min.
Every release before v2.4.0 now stops at the Security Check or at
rsemu#294, none for want of a font or a part of the board.

Why the earlier releases stop, each black-box:

- **Every release before v2.4.0: the supply-chain Security Check.** After
  the Terms of Use these releases ask to "confirm Passport was not tampered
  with during shipping" and then to scan the Security Check QR code from
  `validate.foundation.xyz` (from a run of v2.3.11; v2.1.1, and v2.0.1
  with its delay unblocked as below, show the same first page). That code comes from
  Foundation's validation service for a unit Foundation provisioned; an
  emulated unit, its secure element minted here, has neither, and the flow
  offers no way past it (back returns to the Terms of Use). Foundation's
  own documentation has no skip either: its setup guide lists the Security
  Check as a step, and says "From firmware 2.4.0, Passport Core no longer
  asks for a Security Check (Supply Chain Validation) during setup" and
  that "the check has also been removed from Settings > Advanced"
  (docs.foundation.xyz/passport/setup); the v2.4.0 release notes give the
  reason, "Since Passport Core has not been sold for more than 1 year, the
  Security Check has been removed from onboarding and Settings". Not a gap
  to close in the emulator, and nothing is forged: `setup.inc` stops there
  with a `fail` that says so. These releases also go from the welcome
  screen straight to the setup choice (no "quiet and secure place" page),
  which `setup.inc` allows.
- **v2.0.4-beta to v2.1.2: another text rendering, now read.** Their
  text is drawn with finer anti-aliasing (`656565` and more than a dozen
  grey levels, glyphs placed at sub-pixel offsets), where v2.4.0 draws
  three greys (`6d6d6d`, `9e9e9e`, `cfcfcf`), so the same letter
  binarises to another shape. `passport-batch2.glyphs` now holds those shapes as well, learned
  from these releases' own screens (welcome, setup choice, Terms of Use,
  Security Check; a second template per letter, never a relabel), with
  `space 5` kept as v2.4.0 learned it. They read up to the Security Check,
  and stop there as the releases above. (The earlier matrix had v2.0.4-beta
  to v2.0.7 drawing nothing: they draw, as v2.1.x, and were unread.)
- **v2.0.1, v2.0.2, v2.0.3: a delay that never ends, [rsemu#294](https://github.com/rsemu/rsemu/issues/294).**
  v2.0.1 prints its banner on USART2 and then never draws: the core sits
  in a millisecond delay that counts `SYST_CSR.COUNTFLAG` (from the image's
  code: `0x080B4DAC`, called with a random 1 to 10 ms by the security
  call gate at `0x080B27DC` before every secure-element operation, and for
  the SE wake's 1.5 ms), while the SysTick handler (`0x080AAFAC`, the
  MicroPython port's) reads `SYST_CSR` itself and so clears the flag. In
  rsemu the exception is always taken before the thread's next load, so
  the thread never sees the flag (`r2` stays 7 for seconds); on silicon a
  load of `SYST_CSR` in flight when the counter wraps reads it first, so
  the delay only runs a few ticks long. Confirmed with a scratch copy of
  the image whose handler does not read `SYST_CSR` (never committed): the
  SE answers (`pin_setup_attempt() ERROR: 3 (BLANK PIN!)`, as on v2.4.0),
  the welcome screen is drawn, and setup runs to the Security Check.
  From v2.0.4-beta on the loop is gone (the image's code has no
  `COUNTFLAG` poll; the delay waits on the HAL tick). Blocked on
  rsemu#294; the firmware is not patched. Once it is fixed these releases
  will stop at the Security Check as well.

## Passport Prime: feasibility (research only, 2026-12-15)

No board, no catalog entry: what it would take.

**Hardware** (Foundation-Devices/Passport-Prime-Hardware, CERN-OHL-S v2,
"Passport Gen3" production board rev. D.6, its BOM; the schematic print and
Altium sources are there too):

| part | role |
|---|---|
| Microchip ATSAMA5D28C-D1G-CU | the SoC: one Cortex-A5 (ARMv7-A, VFPv4, NEON) at 500 MHz, with 1 Gbit of DDR2 in the package (the "D1G" SiP); secure boot, TRNG, AES/SHA/TDES, the TrustZone-capable `SAMA5D2` family |
| Kingston EMMC64G-TY29 | 8 GB eMMC: the system |
| Microchip MCP16501 | the SAMA5D2's PMIC |
| ATECC608C | secure element (single wire) |
| OVM7690 | camera (QR codes), as on the Passport |
| Nordic nRF52805 | Bluetooth LE ("QuantumLink"), its own firmware (`Foundation-Devices/prime-ble-firmware`, GPL-3.0-or-later per its README's SPDX line: never read) |
| ST25R95 | NFC reader/writer on SPI |
| BQ24157, BQ27421-G1 | charger, fuel gauge |
| TUSB320 | USB-C configuration channel; USB-C is also data |
| DRV2605 | haptics |
| LTR-303ALS, IS31FL3205 | light sensor, LED driver |
| CAT24C512 | 64 KiB EEPROM |
| display and touch | on a 50-pin board-to-board connector (J6): the panel, its controller and the touch controller are not in the board's BOM `[?]` |

Foundation's marketing names a second secure element; this BOM shows only
the ATECC608C `[?]` (it may sit on another board, or be the SoC's own secure
storage).

**Firmware.** KeyOS, Foundation's own Rust microkernel OS
(`Foundation-Devices/KeyOS`, GPL-3.0-or-later: **never read**, as for the
Passport's firmware). It is published as binaries:
`Foundation-Devices/KeyOS-Releases` keeps the 1.0.0 components in its tree
(`boot.bin` 62 KB, `recovery.bin`, `app.bin`, and the apps as ELF files with
manifests), and its GitHub releases carry update tarballs (`release.tar`,
`.sig`, `manifest.json`: v1.2.0, 1.2.1) and, from 1.4.0-beta1, whole
recovery images (`KeyOS-v1.4.0-beta3-Recovery.bin`, 104 MiB, with a
`.sha256`); 1.3.0 and 1.3.1 have no assets. So the images exist to run,
as the Passport's do; per that repository's README the bootloader is signed
"using SAM-BA and the customer key", i.e. the SAMA5D2's secure boot, so
whether the ROM must also *decrypt* `boot.bin` (secure boot can require an
AES-encrypted bootstrap) is the first thing to establish from the image,
black-box `[?]`. No Microchip boot ROM is published, so the boot would be
direct, past the ROM, as on the STM32 wallets.

**What rsemu would need** (each an issue to file when the work starts):

1. A **SAMA5D2 family crate** (`stm32`'s equivalent): the SAMA5D27/28 memory
   map, PMC and clock tree, PIO4, AIC/SAIC, PIT and TC timers, FLEXCOM
   (USART/SPI/TWI), the SDMMC (eMMC 5.1 and SD), the MPDDRC (the SiP's DDR2
   as RAM), the L2 cache controller (rsemu has an L2C-310), the TRNG,
   AES/SHA/TDES, the SFC fuses, the secure boot's key registers and the
   BSC/backup area, the LCDC or the SPI/8080 path the display actually uses,
   the ISC camera interface, UDPHS (USB device), and the RTC. rsemu has the
   core (`cpu-arm-aprofile`, with VFP) and an A-profile platform base, so
   the work is the SoC's peripherals, not the CPU.
2. The **display** and **touch** controllers once identified (`[?]` above),
   in `rsemu-dev-display` and `rsemu-dev-periph`.
3. **ST25R95** (NFC; rsemu has the ST25DV tag and the ST25R3916 reader,
   not this one), **BQ27421**
   (with rsemu#277's BQ27520 the same family), **BQ24157**, **DRV2605**
   (rsemu has a DRV2624), **TUSB320**, **CAT24C512** (rsemu#278's family),
   **LTR-303ALS**, **IS31FL3205**, **MCP16501**.
4. The **nRF52805** as a second core running its published image, on rsemu's
   nRF52 family, or a declared protocol-level stand-in on its UART as the
   OneKey and BitBox boards have for their BLE parts.
5. The ATECC608C (rsemu's `atmel.atecc` has the 608A and B; the C revision's
   differences are small `[?]`) and the OVM7690 exist.

An estimate: the largest emulator work in the plan since the STM32H7, about
the size of rsemu's K210 or ESP32 families, before the board glue here;
and KeyOS is a multi-process OS on an MMU, so the speed will be the
interpreter's on an A-profile core. Not started; docs/PLAN.md lists it as
deferred.

### Open questions (Batch 2)

- The LCD controller (ST7789-class by its command set and the picture the
  stand-in's set-up gives) and what Foundation's bootloader sends it besides
  (`MADCTL`, `INVON` and the rest are assumed).
- Where each key sits on the keypad (the labels are the firmware's key
  table's; positions not taken from the board).
- What the fuel gauge reports on a unit (the stop-gap's battery is
  invented), whether Foundation's production seals it (the firmware seals
  it itself when it finds it unsealed), and whether any release uses the
  EEPROM (rsemu#278).
- The side power button on PB0 and `PWR_SHDN` on PD14, not modelled. The
  image's board pin table (from the image's code, `0x081C3108`) also lists
  PB2 and PC3, the Founder's `PWR_SHDN` and `BDREV_ADC` pins, which this
  board wires to `RTC_OUT` and nothing; which names they carry there was
  not established, and v2.4.0 runs without either.
