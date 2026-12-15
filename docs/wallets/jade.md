# Blockstream Jade (ESP32 and ESP32-S3 boards)

Four boards, one firmware tree: Jade v1.0 and v1.1 (ESP32), Jade Plus and
Jade Core (ESP32-S3). Models `jade-v1`, `jade-v1-1`, `jade-plus`,
`jade-core`; the `jade` feature.

## Provenance

The firmware (`Blockstream/Jade`) is **MIT** (its `LICENSE`, checked
2026-12-15 through GitHub's licence API), so its source may be read, and
was: the board configurations (`configs/`, `main/Kconfig.projbuild`), the
partition tables, the input and serial code, the RPC dispatch. rsemu's
`esp32` machine file calls Jade "GPL-3.0 as a collection" and read none of
it; the repository's own licence says otherwise. Nothing of Jade's code is
copied here: wltemu speaks its RPC (CBOR, RFC 8949) from what the source
says the messages are.

The hardware sources are the schematics and BoMs Blockstream publishes in
the same repository: `hardware/jade_v1` (the **v1.0** board, Rev A0,
2020-07) and `hardware/jade_v2` (**Jade Plus** v0.3.1). No schematic of the
v1.1 or of the Core is published; for those, the pins are those the
firmware's build configuration drives, which is the board as the firmware
sees it.

## Hardware

| | v1.0 (`jade`) | v1.1 (`jade1.1`) | Plus (`jade2.0`) | Core (`jade2.0c`) |
|---|---|---|---|---|
| SoC | ESP32-D0WDQ6-V3 (BoM: ESP32, 6x6 QFN; the build needs revision 3) | as v1.0 | ESP32-S3-PICO-1-N8R8 (BoM) | as Plus |
| flash / PSRAM | 4 MiB W25Qxx / 4 MiB EspPSRAM (BoM) | as v1.0 | 8 MiB / 8 MiB octal, in package | as Plus |
| panel | ST7789, 1.14" IPS 135 x 240 (BoM: ZJY_IPS_1_14_LCD), driven in landscape | as v1.0 | ST7789P3, 1.9" 170 x 320 (BoM: TC019TQS-3V16), landscape | as Plus |
| input | EVQWKA001 wheel (A GPIO 37, B 38, push 33), front button 21 | jog switch: back 37, forward 39, push 38; front 33 | side buttons 38, 39; front 40 | as Plus |
| power | AXP192 at 0x34 on I2C0 | as v1.0 | STM32G030F6P6 at 0x66 (Blockstream's firmware), AW32257 charger behind it | as Plus, no battery |
| host link | CP2104 USB-UART on UART0 | as v1.0 [?] | native USB OTG (TinyUSB CDC-ACM) | as Plus |
| camera | OV-type on I2S0's DVP (OV2640 [?]) | as v1.0 | GC0308 (BoM) on LCD_CAM | **none** |

The Core is "Jade Core (Jade v2, no camera, no battery)" in the firmware's
own board list (`main/Kconfig.projbuild`, `BOARD_TYPE_JADE_V2C`); the rest
of its board is the Plus's by the same configuration [?].

## Firmware and boot

Blockstream publishes each board's images at
`jadefw.blockstream.com/bin/<board>/` (docs/firmware.md, *Jade*): the
production builds (`jade`, `jade1.1`, `jade2.0`, `jade2.0c`) and the
**development builds** of the same releases (`jadedev`, `jade1.1dev`,
`jade2.0dev`, `jade2.0cdev`), each a zlib-compressed ESP-IDF app image,
`noradio` and `ble` configurations. `wltemu fw list` lists both, the
development builds first: they are the ones that run (below). A scenario's
`image fw:1.0.42` is the `noradio` development build.

The flash is written as Jade's build lays it out
(`src/firmware/jade.rs`): the partition table (`partitions.csv` at 0x9000
on the ESP32 boards, `partitionss3.csv` at ESP-IDF's default 0x8000 on the
S3 boards), the app in `ota_0` (0x10000 / 0x20000), the rest erased, so the
unit starts as a new one. Blockstream publishes no second-stage bootloader:
rsemu's boot stand-in maps and starts the app directly, as the bootloader
would.

Stop-gaps (each named in the board file and in the code):

- **The padding segment** (rsemu#279): release images end in esptool's
  padding segment, loaded at address 0, which the ESP-IDF bootloader skips
  and rsemu's direct boot copies. A scratch RAM at 0 takes it
  (`machines/jade-*.board`).
- **The bootloader's hand-off** (rsemu#280, ESP32): the bootloader leaves
  the crystal and APB frequencies in RTC_CNTL's STORE4/STORE5; without them
  the app's `esp_timer` start-up asserts. The board writes them (40 MHz,
  80 MHz) after building the machine (`src/wallet/jade.rs`, `handoff`).
- **The UART's RX addresses** (rsemu#282, ESP32): ESP-IDF's driver counts
  received bytes from `UART_MEM_RX_STATUS`, which rsemu does not keep, so
  it reads 128 bytes for any non-empty FIFO. The v1 boards fill each
  request to whole 128-byte FIFO loads with `ping` requests and drop their
  replies (`fill`, `is_filler_reply`): the host side sees only its own.
- **The wheel** (rsemu#283, v1.0): rsemu has no rotary encoder; the board
  closes and opens the wheel's two contacts (keypad columns) in quadrature,
  2 ms apart, one detent per press of `wheel-left` / `wheel-right`.

A **production** image (Secure Boot V2 signature block present) gets the
production eFuses: flash encryption and secure boot enabled (rsemu's
`flash-encryption` and `secure-boot`, keys as data, the flash plaintext).
It starts, and then stops in `storage_init` (NVS with keys in the
`nvs_key` partition) with `ESP_ERR_NVS_NOT_INITIALIZED`, which Jade turns
into an abort: see *Open questions*.

## The host link

v1.0 and v1.1: UART0 is the CBOR RPC link (its CP2104 is not modelled: the
host end of UART0's character port is `Wallet::usb_send`/`usb_take`).
Plus and Core: the board's USB host enumerates the OTG port and moves the
bytes on the CDC data interface's bulk endpoints (class 0x0A); UART0's
output is kept for `diag` (a panic's report).

Scenario steps (`src/drive/jade.rs`, docs/automation.md, *Jade steps*):
`jade send METHOD key=value ...` and `jade expect [ok|error] [key=value
...] [within T]`, the result in `$JADE` (bytes as Base64). A temporary
signer (Options -> Temporary Signer) needs no PIN: `auth_user` answers
`true` at once. A wallet set up on the device would set its PIN with
Blockstream's PIN server through the companion app, which no scenario
models yet.

## Status

| model | first screen | driven | scenarios |
|---|---|---|---|
| `jade-v1-1` | 1.0.42 dev | jog switch, front button, serial RPC | `boot.wlt`, `new-wallet.wlt`, `restore-usb.wlt`, `sign-psbt.wlt` |
| `jade-v1` | 1.0.42 dev | wheel, front button, serial RPC | `boot.wlt` |
| `jade-plus` | 1.0.42 dev | side and front buttons, USB RPC | `boot.wlt` |
| `jade-core` | 1.0.42 dev | as Plus | `boot.wlt` |

`scenarios/jade-v1-1/` (1.0.42 development build, `jade-v1-1.glyphs`):

- `boot.wlt`: the first screen ("Set Up Jade", "Uninitialized", the unit
  name from the minted MAC), the carousel stepped both ways.
- `new-wallet.wlt`: Set Up Jade -> Begin Setup -> Create New Wallet; the
  12 words read off the three pages, checked as a valid mnemonic, the
  quiz's four "Confirm word N" answered from them, USB chosen; the RPC
  reports the state `UNSAVED`, no PIN.
- `restore-usb.wlt`: "abandon x11 about" as a temporary signer, by word
  number on the digit spinners (`words-abandon.inc`); over the RPC the
  board type, the BIP-84 account xpub and the first receive address
  (confirmed on the screen) are the mnemonic's.
- `sign-psbt.wlt`: the same wallet signs `unsigned.psbt` over the RPC; the
  output and the fee are read off the review screens, the signed PSBT
  finalizes to a transaction whose input verifies, and the home screen's
  fingerprint, 73C5DA0A, is the mnemonic's.

The matrix over releases: see *Matrix*.

### Matrix

`boot.wlt` over the v1.1's development builds (`wltemu matrix --scenario
scenarios/jade-v1-1/boot.wlt --source jadedev --jobs 2 --versions ...`,
2026-12-15, the `noradio` builds):

| releases | result |
|---|---|
| 1.0.31 – 1.0.42 (12) | **pass**: the first screen ("Setup Jade" before 1.0.37, "Set Up Jade" from it), the carousel both ways; 11 – 20 s each |
| 1.0.30 | **fail**: the splash, then a restart at about 3 s of virtual time, and the PRO core idle after it (not root-caused; *Open questions*) |
| 1.0.21 – 1.0.29 | no result: the runs had not ended after several minutes each and were stopped |
| 0.1.x | not run |

`new-wallet.wlt`, `restore-usb.wlt` and `sign-psbt.wlt` over 1.0.38 –
1.0.42 (2026-12-15): `new-wallet.wlt` **passes on all five** (35 – 50 s
each; the words differ per release, the quiz is read and answered);
`restore-usb.wlt` and `sign-psbt.wlt` **pass on 1.0.42** and stop before
it at the word entry: recovery by BIP-39 word number arrived in 1.0.42
(Jade's CHANGELOG, "Allow recovery via BIP39 word indices"); earlier
releases take each word on a letter keyboard ("Insert word N"), which no
scenario drives yet.

The production builds of every release stop as 1.0.42's does (*Firmware
and boot*).

## Open questions

- **Production builds stop in their NVS start-up.** With the production
  eFuses (flash encryption on), `nvs_flash_generate_keys` /
  `nvs_flash_read_security_cfg` on the encrypted `nvs_key` partition end in
  `ESP_ERR_NVS_NOT_INITIALIZED`; without them Jade's own check
  (`JADE_ASSERT(part_keys->encrypted)`) fails. Which part of rsemu's
  flash-encryption emulation (the ROM's encrypted writes, the cache's
  reads of them) differs from the part is not established yet.
- **The camera delivers no frame when scanning (v1.1).** The QR scanner's
  screen stays black and `esp_camera_fb_get` returns nothing after the
  scanner re-initialises the camera; boot's entropy capture runs. Not
  root-caused; restore and signing go over USB instead.
- **The v1.1's front button is sometimes not taken** on the continue and
  recovery-phrase screens (every other press); the scenarios press again
  until the screen changes. The jog switch's steps are always taken. Not
  root-caused (iot_button's power-save wake-up on GPIO 33 is a suspect).
- **Save states do not load** (rsemu#281: a SPI DMA walk), so the
  scenarios use no `checkpoint`.
- **1.0.30 restarts early** (about 3 s into the boot, after the splash)
  and does not come back; 1.0.21 – 1.0.29 did not finish their runs;
  1.0.31 and later run. Not root-caused.
- The `ble` builds: no radio is modelled (rsemu's Bluetooth registers are
  storage).
- The Plus's power MCU is rsemu's register-file stand-in: the battery reads
  empty.
