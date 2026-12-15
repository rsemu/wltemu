# SeedSigner (Raspberry Pi Zero)

Catalog id `seedsigner`; the board is rsemu's own `seedsigner` machine
(`rsemu-dev-bcm2835`: its `raspi0` plus the Waveshare 1.3" LCD HAT); glue
`src/wallet/seedsigner.rs`; release format `src/firmware/seedsigner.rs`.
Scenarios: `scenarios/seedsigner/`.

## Provenance

SeedSigner (`SeedSigner/seedsigner`, and SeedSigner OS,
`SeedSigner/seedsigner-os`) is MIT: licence-safe to read. Its Python was
read for the menus' order, the button polling and the dice-to-mnemonic
rule the scenarios depend on (`hardware/buttons.py`, `gui/keyboard.py`,
`helpers/mnemonic_generation.py`, `views/`). The hardware is off the
shelf and documented by its makers: the Raspberry Pi Zero (the Raspberry
Pi Foundation's product brief and documentation, Broadcom's *BCM2835 ARM
Peripherals*), Waveshare's wiki for the 1.3inch LCD HAT, the OV5647 camera
module. rsemu's board (rsemu#146) cites the same sources. Facts not
confirmed against a datasheet or a board carry `[?]`.

## Hardware

rsemu's `machines/seedsigner.machine` (it `extends` `raspi0.machine`)
carries the whole device; wltemu adds nothing to the wiring.

| part | wiring | in the model |
|---|---|---|
| BCM2835 (Raspberry Pi Zero v1.3) | ARM1176JZF-S at 1 GHz, 512 MiB SDRAM (the VideoCore's `gpu_mem` at its top) | rsemu `raspi0`: the core (`cpu.arm`, `arm1176jzf-s`), the interrupt controller, both timers, GPIO, SPI0, the SD hosts, DMA, the RNG, the mailbox |
| microSD socket | GPIO 48-53, the SDHOST (the stock device tree's) | `sd.card` holding the release image from block 0, its capacity the image's rounded up to whole MiB (a standard-capacity CSD expresses that; 0.6.0's image is 512 bytes over a whole MiB), the rest erased; `bcm2835.sdhost` |
| ST7789, 1.3" 240 x 240 IPS | SPI0: SCLK GPIO11, MOSI GPIO10, CE0 GPIO8; DC GPIO25; RST GPIO27 and BL GPIO24 (Waveshare's wiki) | `sitronix.st77xx` (`st7789`, normally black, the module turned a quarter anticlockwise); RST and BL not wired (rsemu's machine file says why) |
| joystick and KEY1-KEY3 | UP GPIO6, DOWN GPIO19, LEFT GPIO5, RIGHT GPIO26, PRESS GPIO13, KEY1 GPIO21, KEY2 GPIO20, KEY3 GPIO16, each a switch to ground; SeedSigner turns the Pi's pull-ups on | a one-row `keypad.matrix`, the net pulled up |
| OV5647 camera | CSI-2 to the VideoCore, which owns its I2C too | **a named high-level boundary**: `bcm2835.vchiq` answers for the VideoCore's firmware at MMAL over VCHIQ and fills camera buffers from the host scene `camera` |
| USB OTG | the Zero's data socket | `usb.dwc2`, nothing plugged in: SeedSigner OS's kernel has no USB stack (rsemu's docs) |

Buttons, by the catalog's labels (rsemu's layout names): `up`, `down`,
`left`, `right`, `press`, `key1`, `key2`, `key3`.

### What is a stand-in, by name

- **The VideoCore's boot firmware.** On the board the ARM is held in reset
  while the VideoCore runs `bootcode.bin` and `start_x.elf` off the card;
  rsemu's `bcm2835.boot` does what that firmware is documented to do
  instead (reads `config.txt`, loads the kernel and the device tree,
  applies `dtparam=` and `dtoverlay=`, fills `/chosen/bootargs` from
  `cmdline.txt`, enters the kernel). From the kernel's first instruction on,
  everything is the release's own code.
- **The camera.** The VideoCore's ISP and the sensor are not modelled; the
  MMAL camera component hands picamera the host scene's picture (rsemu's
  `docs/platforms/raspi0.md`, *The camera*). A QR code held up in a scenario
  (`camera qr`) is that scene.
- **The VideoCore's property interface** (clocks, memory, the board's
  identity) is a behavioural model of the mailbox (rsemu's `bcm2835.mbox`).

Not modelled: the backlight (not part of the picture), HDMI, audio, the
thermal sensor (a placeholder that reads back), the VideoCore's own clock
tree beyond what the kernel reads.

## Firmware and boot

Releases: GitHub `SeedSigner/seedsigner`. From 0.6.0 each release carries
one SeedSigner OS card image per Pi model,
`seedsigner_os.<version>.<board>.img`; the catalog's pattern
`seedsigner_os.*.pi0.img` takes the Pi Zero's (0.7.0-rc1's is named
`seedsigner_os.dev.pi0.img`). Before 0.6.0 a release was a 1.2 GB zip of a
Raspberry Pi OS card, not offered. GitHub gives a SHA-256 digest from 0.8.6
on; older images are listed *unverified* (their first-seen hash pinned),
as each release's `seedsigner.<v>.sha256.txt` and its PGP signature are not
checked yet.

The image is a whole card: an MBR, one FAT32 partition from sector 2048
(volume `SEEDSIGNROS` on 0.8.8) with the Pi's boot files, `config.txt`
(`start_x=1`, `gpu_mem=64`, `dtparam=spi=on`, `kernel=zImage`),
`cmdline.txt`, the bcm2708 device trees, `overlays/`, and `zImage`, a
Linux 5.15 kernel whose initramfs holds the root file system, Python and
SeedSigner. `firmware::identify` takes a card whose first FAT volume has a
`config.txt` and the kernel it names (`wltemu inspect` reports it as
`sdcard`); the image carries no version string outside its kernel.

The board puts the image on the card in the socket and powers on. The
card is part of the save state (rsemu's `sd.card`), so what SeedSigner
writes to it (its persistent settings, when turned on) stays with the
unit.

## Timing

Measured on 0.8.8 (release build, the host shared with a load average of
25 to 50):

| milestone | virtual time | host time |
|---|---|---|
| the kernel's first instruction | 0 | 2 s (the card read and the hand-off) |
| splash | about 10 s | about 170 s |
| Home | 15 s | 225 s |

Linux and Python's start dominate: the emulated ARM1176 runs about 16
times slower than the device while the core is busy, and the board idles
fast once SeedSigner waits for a button (WFI). The busy steps after that
cost minutes too: an xpub derived in Python (about 10 s virtual), camera
frames decoded with zbar while UR parts go in, a PSBT parsed and signed.
Practical for scenarios and a matrix, not for a person at the web UI;
rsemu has only the interpreter for the A-profile core
([rsemu#285](https://github.com/rsemu/rsemu/issues/285)). A scenario's
prefix state (`checkpoint seedsigner-home`, about 130 MB) resumes in 3 s,
so only the first run of a matrix version pays the boot.

The machine seed (`OpenOptions::seed`) is refused: rsemu's `raspi0` gives
`bcm2835.rng` no seed parameter
([rsemu#284](https://github.com/rsemu/rsemu/issues/284)).

## Buttons

SeedSigner polls GPIO from Python every 10 ms while it waits for a button
(`HardwareButtons.wait_for`), and not while it draws; a held button repeats
after 225 ms, and the same button again counts as a new press only 250 ms
after the last one was taken. The board's default `press` timing is
therefore 150 ms down and 250 ms apart (`Wallet::key_timing`), and the
scenarios let each screen settle before the next press.

## Status

The four scenarios pass on 0.8.8 (release build, the interpreter, a host
at load average 25 to 120):

| scenario | what | virtual | host |
|---|---|---|---|
| `first-screen.wlt` | boots the card to Home, reads its entries, moves the selection | 16 s | 225 s from power-on, 4 s from `seedsigner-home` |
| `restore.wlt` (`load-abandon.inc`) | "abandon x11 about" as a SeedQR through the camera; the fingerprint on Finalize Seed and on the seed's options; Export xpub, single sig, native segwit, static: `[73c5da0a/84h/0h/0h]zpub...` read off the QR code and checked (fingerprint, path and key) | 28 s | 330 s from power-on |
| `new-seed-dice.wlt` | Tools -> New seed (dice) -> 12 words: 50 rolls entered with the joystick (a path worked out beforehand, `press $K`), the dire warning, the twelve words read off three pages, the backup test skipped, the fingerprint on Finalize Seed (16cf6f87) | 101 s | 200 s from `seedsigner-home` |
| `sign-psbt.wlt` | the PSBT as seven animated UR parts; Review Transaction (60,000 sats), Transaction Math (100,000 in, 60,000 out, 1,000 fee), Will Send (the recipient, in its colour groups), Your Change (39,000 sats, "Address verified!"), Approve; the signed PSBT read off its animated UR, finalized and verified | 37 s | 600 s from power-on |

SeedSigner makes dice seeds as Krux does (SHA-256 of the roll digits, its
first 16 bytes for 12 words), and the rolls of Krux's dice scenario give
the same words here: "right acid medal protect man cricket mad ticket dog
reason dry property".

**A signed PSBT comes back trimmed.** SeedSigner drops each input's
`NON_WITNESS_UTXO` and `WITNESS_UTXO` from the PSBT it shows, keeping the
QR code short; the coordinator that scans it combines it with the PSBT it
made. `btc psbt ... spends ADDRESS AMOUNT` does the same with the outputs
it is told the inputs spend (`btc::psbt::with_spent`), then finalizes and
verifies.

## Release matrix

`wltemu matrix --model seedsigner --versions all` over the nine `pi0`
images, 0.6.0 to 0.8.8 (2026-12-15, release build, two jobs, prefix states
kept). Every image boots Linux and the application to Home.

| scenario | passes | does not |
|---|---|---|
| `first-screen.wlt` | 0.7.0-rc1 to 0.8.8 (8) | 0.6.0: its text renders with other bitmaps, the font is still being taught them |
| `restore.wlt` | 0.8.7, 0.8.8 | 0.7.0-rc1 to 0.8.6 load the SeedQR and pass both fingerprint checks, then stop: their Export xpub asks for a coordinator instead of the QR format (the scenario's header); 0.6.0: font |
| `new-seed-dice.wlt` | 0.8.0 to 0.8.8 (6): the same twelve words and fingerprint on every one | 0.7.0-rc1, 0.7.0: Home does not take the joystick's press after a direction (*Open questions*); 0.6.0: font |
| `sign-psbt.wlt` | 0.7.0-rc1 to 0.8.8 (8): the same signed transaction from each, verified | 0.6.0: font |

Between releases the screens differ in words ("Review PSBT" until 0.8.5,
"Review Transaction" on 0.8.8; "I Understand" and "I understand"), in
layout (the Tools menu, the seed's options) and in the text's bitmaps
(0.6.0's face, the hex digits before 0.8.5): the scenarios wait for the
part of a title every release shares, read amounts and addresses over the
whole screen, and the font holds each release's variant of a letter.

### The font

SeedSigner draws antialiased TrueType text (OpenSans) with PIL; the glyph
matcher binarises it, so a letter has a template per background it is read
on (white on black, white on the grey of a button, black on the orange of
the selected one, and a region's reading differs from the whole screen's).
The scenarios read titles and data on black, and a button's label inside
its region. Screens that warn (Caution, the xpub details) pulse an orange
frame and never settle: the scenarios wait for their text instead. The
font, `seedsigner.glyphs`, is learned from these renders and kept out of
the repository (docs/automation.md, *Reading text*).

## Open questions

- Whether the Pi Zero's RNG block feeds SeedSigner OS's entropy pool on the
  device (the catalog marks the BCM2835 as the entropy source `[?]`).
- 0.7.0 and 0.7.0-rc1 on Home: after a joystick direction, the press is not
  taken, however long after the release it comes (300 ms and 1.5 s tried).
  Those releases (and 0.8.0, where it works) lock a click until
  `RPi.GPIO`'s rising-edge callback for the last button's release has run
  (`HardwareButtons.wait_for`'s `release_lock`, read in their source). The
  board's side was measured: `GPREN0` has the eight buttons' bits set, the
  release latches `GPEDS0` and raises GPU IRQ 49, and the kernel clears it
  within 20 us. Where the callback is lost, between the kernel's GPIO IRQ,
  sysfs and the Python thread, is not established; a real 0.7.0 unit was
  not to hand to compare.

## Next

- Verify the older images' SHA-256 against each release's signed
  `sha256.txt` (SeedSigner's release key is in its repository).
- The Pi Zero 2 W image (`pi02w`, a BCM2710A1: Cortex-A53) needs a
  board rsemu does not have.
