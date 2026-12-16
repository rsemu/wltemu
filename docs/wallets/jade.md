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
- **The flash's dual and quad reads** (rsemu#287, ESP32): ESP-IDF reads the
  ESP32's flash in DIO/QIO mode with a 28-bit address phase (the address
  and four mode bits, `hal/spi_flash_hal_common.inc`), which rsemu's SPI1
  sends shifted by four bits, so every `esp_flash_read` reads a sixteenth
  of the way into the flash. NVS writes its items, reads them back from
  erased flash, and erases them: nothing Jade stores survives, and with an
  idle timeout of 0 its idle task dims the screen at every one-minute
  check, so the next press only wakes it (*Input*). The board moves the
  `flash.spinor` to a bus of its own and puts
  `wltemu.esp32-flash-read-fix` in its place (`src/wallet/esp32fix.rs`,
  shared with LNbits' T-Display), which re-cuts a `BBh`/`EBh` read's
  address bytes from the 28-bit value, makes up the part's mode and dummy
  clocks the controller does not send, and passes everything else through.
- **The S3's ADC conversions** (rsemu#320, Plus and Core): rsemu maps the
  S3's SENS block as RAM, so a one-shot SAR ADC conversion on the RTC
  controller never sets `DONE`; ESP-IDF v5.3's start-up calibrates the
  ADC that way, and 1.0.33 spun there for ever. A region in place of
  `sens` shows `DONE`, with a result of 0, while `START` is set
  (`src/wallet/esp32fix/s3sens.rs`).

### Production images

A **production** image (a Secure Boot V2 signature block after the image)
runs on a production board: flash encryption and secure boot enabled in its
eFuses (rsemu's `flash-encryption` and `secure-boot`: keys minted from the
seed, as data), and what a provisioned unit's first boot has burnt besides.
Production 1.0.42 runs the v1.1 scenarios as the development build does.
Two stop-gaps get it there, both for the ESP32 boards:

- **The eFuses of a provisioned unit** (rsemu#288). ESP-IDF's start-up
  (`init_efuse`) finds `FLASH_CRYPT_CNT` not in release mode and
  `UART_DOWNLOAD_DIS` clear (Jade builds with
  `CONFIG_SECURE_DISABLE_ROM_DL_MODE`) and burns them; rsemu's eFuse
  controller has `EFUSE_CONF`'s program and read opcodes swapped (ESP-IDF
  `efuse_defs.h`: write 0x5A5A, read 0x5AA5), so nothing is burnt, the
  check of the written data fails, `init_efuse` returns `ESP_FAIL` and the
  app aborts before its scheduler runs (Jade's `abort()` wrapper then
  faults on a missing task). The board burns, through the controller under
  both opcode pairs, what ESP-IDF's release-mode, Secure Boot V2 first boot
  leaves (`bootloader_support`'s `esp_flash_encryption_enable_secure_features`,
  `esp_flash_encryption_set_release_mode`,
  `esp_secure_boot_enable_secure_features`): `FLASH_CRYPT_CNT` 0x7F,
  `UART_DOWNLOAD_DIS`, `DISABLE_DL_ENCRYPT`/`DECRYPT`/`CACHE`,
  `JTAG_DISABLE`, `CONSOLE_DEBUG_DISABLE`, and the write disables of
  `EFUSE_RD_DISABLE` and `DIS_CACHE` (`src/wallet/jade.rs`, `provision`).
- **The flash-encryption block** (rsemu#289). Jade's NVS is encrypted, its
  keys in the encrypted `nvs_key` partition; ESP-IDF writes an encrypted
  partition through the ESP32's flash-encryption block at 0x3FF5B000, which
  rsemu does not map. rsemu models no flash encryption at all (the cache
  reads the flash as stored), so a read-only block of ones stands in
  (`machines/jade-esp32-production.board`): `DONE` reads set, and the page
  program writes the plaintext, which the cache reads back. The NVS keys
  are then ESP-IDF's fixed patterns `nvs_flash_generate_keys` writes (on a
  real unit they are those patterns decrypted with the unit's key); NVS
  encryption itself runs on them as on the part.

The Plus and Core production builds (ESP32-S3) run the four scenarios as
their development builds do (1.0.42; *Matrix*), behind five more
stop-gaps, all made for a signed image on an S3 board but the two DMA
modes, which every S3 board has:

- **The eFuses of a provisioned unit** (rsemu#293, rsemu#288). The S3's
  eFuse HAL programs through the ROM's `ets_efuse_clear_program_registers`
  and `ets_efuse_rs_calculate`, which rsemu's ROM model lacks, so the
  first burn stops the app. The board burns, through the controller under
  both opcode pairs (`PGM_DATA0`, `BLK_NUM` in `EFUSE_CMD`), what ESP-IDF's
  release-mode, Secure Boot V2 first boot and the app's own start-up would
  (`bootloader_support`'s `esp32s3/flash_encryption_secure_features.c`,
  `esp32s3/secure_boot_secure_features.c`,
  `esp_flash_encryption_set_release_mode`; `efuse/src/esp_efuse_startup.c`,
  `init_efuse`), under Jade's production configuration
  (`configs/production/sdkconfig_jade_v2_prod.defaults`):
  `SPI_BOOT_CRYPT_CNT` 7, `DIS_DOWNLOAD_MANUAL_ENCRYPT`,
  `DIS_DOWNLOAD_ICACHE`/`DCACHE`, `SOFT_DIS_JTAG`, `DIS_PAD_JTAG`,
  `DIS_USB_JTAG`, `DIS_DIRECT_BOOT`, `DIS_DOWNLOAD_MODE`, the unused
  secure-boot digests revoked, the key purposes' and key blocks' write
  disables, `UART_PRINT_CONTROL` 3 ("Disable", `BOOT_ROM_LOG_ALWAYS_OFF`)
  (`src/wallet/jade.rs`, `S3_PRODUCTION_FUSES`).
- **The attestation a Plus leaves the factory with.** A production Plus or
  Core draws nothing at all (its GUI shows "awaiting attestation data",
  a blank screen: `gui.c`, `gui_awaiting_attestation_data`) until
  Blockstream's factory has registered its attestation key
  (`register_attestation`, `main/attestation/attestation.c`): an HMAC key
  in eFuse `KEY5` with purpose `HMAC_DOWN_DIGITAL_SIGNATURE`, read- and
  write-protected, `WR_DIS.RD_DIS` burnt after it, and the `attest`
  partition (0x7FF000) holding the DS-encrypted RSA-4096 key, its public
  PEM, Blockstream's signature over it and the SHA-256 of the lot. The
  board mints all of it from the machine seed (`attest_hmac_key`,
  `attest_partition`): the key, the encrypted key blob, a placeholder PEM
  and signature. Jade checks only the record's shape and hash at boot.
  Blockstream's signature cannot be minted and the S3's Digital Signature
  peripheral is not modelled, so `sign_attestation` gives nothing a
  verifier accepts.
- **A ROM function** (rsemu#316): `init_efuse` reads the ROM log setting
  with `ets_efuse_get_uart_print_control`, which rsemu's S3 ROM model
  lacks; the board answers it from the eFuse read register, in front of
  rsemu's ROM handler (`src/wallet/esp32fix/rom.rs`).
- **The XTS-AES flash-encryption block** (rsemu#319, the S3's half of
  rsemu#289): ESP-IDF writes an encrypted partition through the block at
  0x600CC000, which rsemu does not map; a read-only block whose `STATE`
  reads 3 stands in (`machines/jade-s3-production.board`), the page
  program writing the plaintext as on the ESP32 boards.
- **DMA-AES and DMA-SHA** (rsemu#317, rsemu#318): ESP-IDF's S3 crypto runs
  through the accelerators' DMA modes, which rsemu does not model: an AES
  operation (every encrypted NVS access) waits for ever, and a SHA of 64
  bytes or more returns a wrong digest (the attestation record's hash
  check aborts the app). Two regions in front of `esp32.aes` and
  `esp32.sha` run a DMA start through rsemu's GDMA seam, the SHA's blocks
  folded in by rsemu's own Typical-mode engine
  (`src/wallet/esp32fix/s3dma.rs`). This one is on the development builds'
  boards too: their hashes were wrong before it (silently: nothing the
  scenarios check used them).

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

The web UI's **Jade host** panel (web/README.md, *Host panels*;
`src/drive/jade/live.rs`) speaks the same RPC from the page, in the tab and
over `wltemu serve`: the version info, a mnemonic restored as a temporary
wallet over the RPC (`debug_set_mnemonic {mnemonic, passphrase?,
temporary_wallet}`, which Jade's dispatcher offers only in builds with
`CONFIG_DEBUG_MODE`, `main/process/dashboard.c`; none of the published
images, the development channel's included, is such a build: 1.0.42 dev
refuses it, as any method it does not offer before a wallet is unlocked,
with -32002 "hardware locked or uninitialized", so the wallet is restored
on the device, Options -> Temporary Signer), the account xpub, an address shown,
a message and a PSBT signed (confirmed on the device face). PIN setup is
not offered: the panel says that it needs the PIN server, which wltemu does
not model.

## Input

The v1.1's jog switch and front button, and the v1.0's wheel push and
front button, are ESP-IDF `iot_button`s polled every 5 ms; a press is
taken on release (`main/input/navbtns.inc`, `selectbtn.inc`). Two things
about the firmware itself decide how a script presses:

- **Redraws lag.** Text on the recovery-phrase pages, the word quiz and the
  digit spinners is drawn over random letters ("noise", `main/gui.c`), one
  `get_random()` per character, and on the v1 boards each of those reads
  the AXP192's VBUS voltage and current with a 20 ms sleep between the two
  registers of each (`main/power/jadev11.inc`, `power_get_vusb`,
  `power_get_iusb`). A recovery-phrase page takes 1.4 to 1.8 s to appear.
  A press made before a redraw has landed acts on what the firmware has,
  not what the screen shows: scripts wait for the screen to change, then
  settle, before the next press (`scenarios/jade-v1-1/words-abandon.inc`).
- **A dimmed screen eats a press.** Jade's idle task checks once a minute
  and dims the backlight after 90 s without a press (or at once if its
  idle timeout reads as 0); a press on a dimmed screen only wakes it
  (`main/idletimer.c`, `idletimer_register_activity`). The backlight is the
  AXP192's and does not show in the picture. Before the flash read
  stop-gap (rsemu#287) every setting read back as missing, so every
  one-minute check dimmed the screen and the next press was lost: the
  "every other press" the scenarios used to retry.

## Status

| model | first screen | driven | scenarios |
|---|---|---|---|
| `jade-v1-1` | 1.0.31 – 1.0.42, dev and production | jog switch, front button, serial RPC | `boot.wlt`, `new-wallet.wlt`, `restore-usb.wlt`, `sign-psbt.wlt` |
| `jade-v1` | 1.0.31 – 1.0.42, dev and production | wheel, front button, serial RPC | `boot.wlt`, `new-wallet.wlt`, `restore-usb.wlt`, `sign-psbt.wlt` |
| `jade-plus` | 1.0.32 – 1.0.42 dev, 1.0.33 – 1.0.42 production; the RPC 1.0.32, 1.0.33 and 1.0.42 only (rsemu#321) | side and front buttons, USB RPC | `boot.wlt`, `new-wallet.wlt`, `restore-usb.wlt`, `sign-psbt.wlt` |
| `jade-core` | 1.0.39 – 1.0.42, dev and production; the RPC 1.0.42 only (rsemu#321) | as Plus | `boot.wlt`, `new-wallet.wlt`, `restore-usb.wlt`, `sign-psbt.wlt` |

`scenarios/jade-v1-1/` (`fw:1.0.42`, the development build; `jade-v1-1.glyphs`):

- `boot.wlt`: the first screen ("Set Up Jade", "Uninitialized", the unit
  name from the minted MAC), the carousel stepped both ways.
- `new-wallet.wlt`: Set Up Jade -> Begin Setup -> Create New Wallet; the
  12 words read off the three pages, checked as a valid mnemonic, the
  quiz's four "Confirm word N" answered from them, USB chosen; the RPC
  reports the state `UNSAVED`, no PIN.
- `restore-usb.wlt`: "abandon x11 about" as a temporary signer, by word
  number on the digit spinners (`words-abandon.inc`), or before 1.0.42 on
  the letter keyboard (`letters-abandon.inc`); over the RPC the
  board type, the BIP-84 account xpub and the first receive address
  (confirmed on the screen) are the mnemonic's.
- `sign-psbt.wlt`: the same wallet signs `unsigned.psbt` over the RPC; the
  output and the fee are read off the review screens, the signed PSBT
  finalizes to a transaction whose input verifies, and the home screen's
  fingerprint, 73C5DA0A, is the mnemonic's.

`scenarios/jade-v1/` (the v1.0): the same four. The screens are the
v1.1's, so its includes are shared (`../jade-v1-1/restore-abandon.inc`
and the rest); they step with `$PREV`/`$NEXT`, which the v1.1's
scenarios set to `left`/`right` and the v1.0's to the wheel's
`wheel-left`/`wheel-right`.

`scenarios/jade-plus/` and `scenarios/jade-core/` (`jade-plus.glyphs`,
the Plus's 320 x 170 screen): the same four, on includes of their own in
`jade-plus/` (`new-wallet.inc`, `restore-abandon.inc`, `words-abandon.inc`:
the Plus's geometry), shared by the Core. The Core, with no camera, has no
Scan SeedQR tile (Options is one step right, `$OPTIONS`), no Scan QR in its
restore menu (`$TO12`), and neither the CompactSeedQR export nor the
Select Connection screen. On the Plus the receive address is shown in
groups of four characters.

The matrix over releases: see *Matrix*.

### Matrix

The v1.1's development builds (`wltemu matrix --model jade-v1-1 --source
jadedev --jobs 2 --no-prefix-state --scenario scenarios/jade-v1-1/
{boot,new-wallet,restore-usb,sign-psbt}.wlt --versions ...`, 2026-12-15,
the `noradio` builds):

| releases | result |
|---|---|
| 1.0.31 – 1.0.42 (12) | **all four pass** (48 runs): boot in 7 – 15 s of wall time, new-wallet 18 – 23 s, restore-usb and sign-psbt 31 – 39 s |
| 1.0.21 – 1.0.30 (9) | **fail**: the splash, then a panic about 2.3 s in (rsemu#291) and a restart that never comes back (rsemu#292); *Older releases* |
| 0.1.x | not run |

The scenarios carry what changed between releases: "Setup Jade" before
1.0.37 and "Set Up Jade" from it; "temporarily login using" before 1.0.37,
"log in with" from it; recovery by BIP-39 word number from 1.0.42 (Jade's
CHANGELOG, "Allow recovery via BIP39 word indices") and on the letter
keyboard before it (`words-abandon.inc`, `letters-abandon.inc`; the
restore takes whichever the release offers); the address on the PSBT
review cut to one line before 1.0.42; "Sign Transaction" in 1.0.42,
"Send Transaction" before.

The v1.1's production builds (`--source jade`, the same scenarios,
2026-12-15): **1.0.31 – 1.0.42 all four pass** (48 runs), as the
development builds do (*Production images*).

The other boards (`wltemu matrix --model jade-v1|jade-plus|jade-core
--source jade|jadedev --jobs 2 --no-prefix-state --scenario
scenarios/<board>/{boot,new-wallet,restore-usb,sign-psbt}.wlt
--versions <every release the board has from 1.0.31>`, the `noradio`
builds, 2026-12-17; `--versions all` would add each release's `ble`
build, whose radio is not modelled, and on the v1.0 the 0.1.x and
1.0.21 – 1.0.30 releases of *Older releases*):

| board, builds | releases | result |
|---|---|---|
| `jade-v1`, production | 1.0.31 – 1.0.42 (12) | **48 of 48 pass**, in 451 s |
| `jade-v1`, development | 1.0.31 – 1.0.42 (12) | **48 of 48 pass**, in 406 s |
| `jade-plus`, production | 1.0.33 – 1.0.42 (10) | **8 of 40**: 1.0.33 and 1.0.42 pass all four; 1.0.34 – 1.0.41 stop at their first RPC |
| `jade-plus`, development | 1.0.32 – 1.0.42 (11) | **12 of 44**: 1.0.32, 1.0.33 and 1.0.42 pass all four; 1.0.34 – 1.0.41 as production |
| `jade-core`, production | 1.0.39 – 1.0.42 (4) | **4 of 16**: 1.0.42; 1.0.39 – 1.0.41 stop at their first RPC |
| `jade-core`, development | 1.0.39 – 1.0.42 (4) | **4 of 16**: as production |

On the Plus and Core, 1.0.34 – 1.0.41 draw every screen the scenarios
drive (the restore enters its words on the letter keyboard,
`jade-plus/letters-abandon.inc`), but their USB never enumerates: the
TinyUSB those releases build in (`espressif/tinyusb` 0.17.0~2 and
0.18.0~1, Jade's `main/idf_component.yml`) asserts on a control
transfer's status stage (`usbd_control_xfer_cb 157: ASSERT FAILED` on
UART0) and the host's `SET_CONFIGURATION` ends in babble (rsemu#321;
1.0.33's 0.15 and 1.0.42's 0.21 enumerate). The Core's 1.0.40 and 1.0.41
production `new-wallet.wlt` also read words off the screen that do not
make a mnemonic; not looked into, as the RPC stops it anyway.

### Older releases

1.0.21 to 1.0.30 are built with ESP-IDF v5.0.2 to v5.1.3 (their
`esp_app_desc_t`), whose ESP32 newlib is the mask ROM's. ESP-IDF calls the
ROM's `_cleanup_r` on every task deletion, and rsemu's ROM model, which
installs it as each task's cleanup hook in its own `__sinit`, does not
model it (rsemu#291): Jade deletes its boot camera task about 2.3 s in,
the call raises, and Jade panics. The restart after the panic does not
reboot the app (rsemu#292): the APP CPU is never released and the PRO CPU
spins in a FreeRTOS list (1.0.28, 1.0.30, traced) or faults again and again
(1.0.21, which is also slow in wall time: why its runs never ended). No
stop-gap: a ROM function cannot be supplied from a board. 1.0.31
(ESP-IDF v5.2.2) and later do not call it.

## Open questions

- A save state of a Jade does not load: `snapshot error: a DMA descriptor
  walk 2560 bytes into a 0-byte buffer` (rsemu-dev-esp32 0.2.3,
  `dmadesc.rs` `Walker::load`, which refuses a walk whose descriptor is
  done but whose byte count was kept). Seen loading a state saved after
  `restore-abandon.inc` (2026-12-17), in the CLI's `--load-state` and the
  web UI alike; an rsemu issue to file.

- **The v1 boards' camera sees black** (rsemu#290). Frames arrive (the
  scanner's preview is redrawn every 50 ms), but every pixel is 0: with
  Jade's 20 MHz XCLK, esp32-camera samples in I2S `RX_FIFO_MOD` 3
  (`SM_0A00_0B00`, "fifo receives 00 s1 00 00") and reads each pixel from
  bits 23:16 of the FIFO word (`target/esp32/ll_cam.c`, v2.1.7, Apache-2.0),
  where rsemu's I2S puts a 32-bit-mode sample in bits 15:0. Boot's
  entropy capture never looked at the pixels, which is why it seemed to
  work. No board-side stop-gap (the receiver's `data-shift` stops at 8):
  restore and signing go over USB until rsemu takes the fix.
- **Save states do not load** (rsemu#281: a SPI DMA walk), so the
  scenarios use no `checkpoint`. Checked 2026-12-17: rsemu#279 – #293,
  #299, #300 and #305 are all open and rsemu-dev-esp32 0.2.3 /
  rsemu-core 0.2.7 are the newest releases, so every stop-gap stays.
- **Plus and Core 1.0.34 – 1.0.41 do not enumerate on USB** (rsemu#321,
  *Matrix*).
- **1.0.21 – 1.0.30** panic early and do not come back (rsemu#291,
  rsemu#292; *Older releases*).
- The Plus's camera (GC0308 on the S3's LCD_CAM) is untried.
- The `ble` builds: no radio is modelled (rsemu's Bluetooth registers are
  storage).
- The Plus's power MCU is rsemu's register-file stand-in: the battery reads
  empty.
