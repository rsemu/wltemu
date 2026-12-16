# LNbits hardware wallet ("Bowser") on off-the-shelf ESP32 boards

LNbits' hardware wallet, called Bowser in its releases, is one Arduino-ESP32
sketch built for several boards anyone can buy. None of these boards has a
secure element. Models: `lnbits-tdisplay` (runs), `lnbits-cyd` and
`lnbits-3248s035c` (planned). Feature: `lnbits`.

## Provenance

The firmware (`lnbits/hardware-wallet`) is **MIT**: its `LICENSE` file,
checked 2026-12-15 through GitHub's licence API. Its source may be read,
and was read: the board profiles (`wallet/boards/<target>/profile.h`,
`tft_setup.h`), the serial commands (`wallet/7xx_cmd_*.ino`), the session
cipher (`500_crypto.ino`), the input handling (`210_keypad.ino`), the UI
(`200_ui.ino`), the build and packaging scripts (`tools/`). The libraries it
vendors are also permissive: TFT_eSPI (FreeBSD/MIT), libwally-core
(BSD/MIT), tiny-AES-c (Unlicense). Nothing of its code is copied here.
wltemu speaks its serial protocol from what the source says the messages
are.

The hardware sources are:

- LILYGO's `Xinyuan-LilyGO/TTGO-T-Display` repository (MIT): its README
  pinout (board V18: the ST7789 on MOSI 19, SCLK 18, CS 5, D/C 16, RST 23,
  backlight 4; buttons on 35 and 0; battery ADC 34, its enable 14) and the
  schematic `schematic/ESP32-TFT(6-26).pdf` (an ESP32 in QFN48, a W25Q32, a
  40 MHz crystal, S1 on IO0). The README also says to build with PSRAM
  disabled and 4 MB of flash.
- For the touch boards: Bowser's profiles, which cite the community pin
  list `witnessmenow/ESP32-Cheap-Yellow-Display` (`PINS.md`).

## Hardware

| | T-Display (`lilygo_tdisplay`) | ESP32-2432S028R, "CYD" (`esp32_2432s028r`) | ESP32-3248S035C (`esp32_3248s035c`) |
|---|---|---|---|
| SoC | ESP32-D0WDQ6, 4 MiB W25Q32, no PSRAM (schematic) | ESP32-WROOM-32 [?] | as the CYD [?] |
| panel | ST7789V, 1.14" IPS 135 x 240, on VSPI, drawn in landscape | ILI9341, 2.8" 240 x 320, on HSPI (MOSI 13, MISO 12, SCLK 14, CS 15, D/C 2) | ST7796, 3.5" 320 x 480, on HSPI |
| input | two buttons: GPIO 0 (accept, `#`) and 35 (cancel, `*`); an optional 4 x 3 keyboard module (columns 33, 32, 25; rows 21, 27, 26, 22) | XPT2046 resistive touch, bit-banged (CLK 25, MOSI 32, MISO 39, CS 33, IRQ 36) | GT911 capacitive touch on I2C |
| storage | optional microSD module on HSPI (17, 2, 15, 13) | microSD on board | microSD on board |
| host link | USB-UART bridge (CH9102F or CP2104 by board batch [?]) on UART0 | as the T-Display [?] | as the T-Display [?] |
| in rsemu | `esp32`, rewired | needs an ILI9341 (rsemu#301) and an XPT2046 (rsemu#302) | needs an ST7796 (rsemu#303) |

The Waveshare ESP32-C6-LCD-1.3 target is an ESP32-C6 (RISC-V), which rsemu
does not have; it is not in the catalog.

## Firmware

Each tagged release on GitHub (docs/firmware.md, *LNbits*) publishes, per
available board, a zip for ESP Web Tools and the bare app image:
`Bowser-Wallet-v<version>-<target>.zip` (0.8.1 on; `Bowser-HWW-v0.8.0-<target>.zip`;
0.7.1's `Bowser-HWW-firmware-v0.7.1.zip`, the T-Display alone, from a build
for `esp32:esp32:lilygo_t_display`). The zip holds the Arduino core's
second-stage bootloader, the partition table, `boot_app0.bin` (the OTA
data selecting `app0`), the app `wallet.ino.bin`, the `manifest.json` that
says where each goes (0x1000, 0x8000, 0xE000, 0x10000) and
`ESP_IMAGE_SHA256.txt`, the SHA-256 the app image carries at its end.
wltemu takes the zip (`firmware::lnbits`): the flash is erased and each part
written at its offset, as the web installer does (`new_install_prompt_erase`),
so the unit starts as a new one. The bootloader in the flash boots the app,
as on the board: rsemu's boot stand-in only plays the mask ROM.

Earlier releases (0.1 to 0.5) are not release assets: they sit in the
repository's `installer/firmware/esp32/v0.x/`, and are not fetched.

## The board (`machines/lnbits-tdisplay.board`)

rsemu's `esp32` machine is described wired as the Jade v1.1; the T-Display
is that machine with no PSRAM, no camera and no AXP192, its ST7789V on
VSPI (TFT_eSPI's default port on the ESP32) with D/C on GPIO 16, and its
two buttons on GPIO 0 and 35. TFT_eSPI drives the panel by writing the SPI
controller's registers itself and toggles D/C and CS through the GPIO
registers; rsemu's transaction-level SPI takes that as it is.

Stop-gaps, each named in the board file and the code:

- **The address of a dual- or quad-I/O flash read** (rsemu#287): rsemu's
  `esp32.spi` sends ESP-IDF's 28-bit address phase shifted by four bits,
  so every `esp_flash_read` reads 1/16th of the way in. Without a fix
  SPIFFS never mounts and the app's own image check fails ("Hash
  unavailable"). The flash moves to a bus of its own and a wltemu part on
  the controllers' bus (`wltemu.esp32-flash-read-fix`,
  `src/wallet/esp32fix.rs`, shared with the Jade v1 boards) takes a
  `BBh`/`EBh` frame's four address bytes back to the address and sends the
  three the flash expects; the controller's dummy byte on two lines then
  completes the flash's mode clocks (on a read that has none, the stop-gap
  makes them up). With it SPIFFS formats, mounts and reads back, and the
  hash the device shows is the release's.
- **A ROM function of a QIO bootloader** (rsemu#305): 0.7.1's second-stage
  bootloader, built for a QIO flash, calls the ROM's
  `esp_rom_spiflash_select_qio_pins` before it switches to quad I/O;
  rsemu's ROM model lacks it, and the board answers it in front of rsemu's
  ROM handler with a return: rsemu's IO_MUX is storage and its flash bus
  has no pads to route (`src/wallet/esp32fix/rom.rs`). The quad reads
  that follow (`EBh`) go through the read-address stop-gap above.
- **The pull-ups of the keyboard module's rows** (rsemu#300): the firmware
  scans the optional keyboard at every prompt and waits for all keys up;
  with no module its rows read high through the pad pull-ups it enables,
  which rsemu's IO_MUX (storage) does not model, so an unwired input reads
  low. The four row inputs are tied high.
- **The panel's colour filter** (rsemu#299): the T-Display's module is
  wired BGR, which TFT_eSPI answers with `MADCTL`'s BGR bit; rsemu's
  `sitronix.st77xx` has no filter-order property, so the captured picture's
  red and blue are swapped back (`src/wallet/lnbits.rs`, `bgr`).
- **Whole UART FIFO loads** (rsemu#282): each line the host sends is padded
  with newlines to a whole 128-byte FIFO load; Bowser skips empty lines.
- **The padding segment** (rsemu#279): the scratch RAM at address 0, as on
  the Jade boards, for a direct app boot; the release's own bootloader does
  not need it.

Not modelled: the keyboard module (rsemu#300: a pin whose output is
disabled drives low, so a scanned matrix reads every column at once), the
microSD module, the backlight, the battery.

## The host link

Bowser reads one command per line on UART0 at 9600 baud and answers in
lines (`wallet/701_events.ino`, `700_commands.ino`; the README's *Device
commands*). The bridge chip is not modelled as a part: UART0's character
port is `Wallet::usb_send`/`usb_take`. What it does to timing is: the host's
bytes reach UART0 at the line rate, 9600 baud, a FIFO load (128 bytes) at
a time (`src/wallet/lnbits.rs`, `LOAD_NS`). rsemu's UART takes bytes from
its port much faster than that; fed at once, a long command (a `/restore`,
384 bytes once encrypted) left 0.8.0 deaf to every later command. The
Arduino core's receive buffer (256 bytes) overrunning is the likely cause,
not traced further: at the line rate it does not happen.

- `/ping <token>`: `/ping 0 <device id>` (a random id minted at the first
  boot and kept in SPIFFS); a device with no wallet says `/new` first.
- `/pair <pubkey>`: within 10 s of the end of start-up (after the firmware
  hash prompt), the host's secp256k1 public key, x and y in 128 hex digits.
  The answer is `/pair 0 <device pubkey>`; the shared secret is the x
  coordinate of the ECDH product (`legacyCompatibleEcdh`), and the device
  shows `Confirm` / `Code:` and the first five hex digits of the SHA-256
  of the secret's hex, in capitals.
- From then on every command but `/ping`, `/pair` and `/check-pairing`, and
  every answer to one, is a hex line: AES-256-CBC under the secret of
  `"<length> <message>"` padded with spaces, then the 16-byte IV
  (`500_crypto.ino`). The PSBT transfer's acknowledgements and review
  progress stay in clear.
- `/restore <password> <words>`, `/wipe <password>` (a new 24-word wallet
  from the hardware RNG), `/password <password> [<passphrase>]`,
  `/xpub <network> <path>` (`/xpub 1 <xpub> <fingerprint>`),
  `/address <network> <path> [<address>]`, `/seed <n>` (word n on the
  screen only; the accept button shows the next), `/psbt-begin`,
  `/psbt-chunk`, `/psbt-commit` (64-character Base64 chunks), then each
  output and the fee reviewed and accepted on the device, `/sign`, a last
  accept, and `/sign <inputs signed> <psbt>`.

A password-protected wallet record is written to SPIFFS
(PBKDF2-HMAC-SHA256, 100 000 iterations, `505_wallet_storage.ino`): a
restore or a wipe takes about 35 s of virtual time on the emulated board.

Scenario steps (`src/drive/lnbits.rs`, docs/automation.md, *LNbits steps*):
`lnbits pair`, `lnbits send /COMMAND ...`, `lnbits expect /COMMAND [WORD
...] [within T]` and `lnbits psbt NETWORK BASE64`. The host key and IVs are
minted from fixed labels, so a run replays bit for bit; the device's come
from its RNG, which the machine seed drives.

The web UI's **LNbits host** panel (web/README.md, *Host panels*;
`src/drive/lnbits/live.rs`) is the same link from the page, in the tab and
over `wltemu serve`: pairing (the code beside the one the device shows),
`/restore`, `/wipe`, `/password`, `/xpub`, `/address`, the PSBT transfer
with each acknowledgement awaited by the session itself, `/sign`, and any
command line. The device's buttons stay the page's: the hash screen at
first boot, the pairing window and the PSBT review are answered on the
device face.

## Status

| model | first screen | driven | scenarios |
|---|---|---|---|
| `lnbits-tdisplay` | 0.8.0 – 0.8.3 | two buttons, serial commands, the paired session | `first-screen.wlt`, `new-wallet.wlt`, `restore.wlt`, `passphrase.wlt`, `sign-psbt.wlt` |
| `lnbits-cyd` | — | — | needs rsemu#301, #302 |
| `lnbits-3248s035c` | — | — | needs rsemu#303 |

`scenarios/lnbits-tdisplay/` (font `lnbits-tdisplay.glyphs`, learned from
renders: TFT_eSPI's GLCD font at sizes 1, 2 and 3):

- `first-screen.wlt`: a freshly written flash boots (the Arduino bootloader,
  the app, SPIFFS formatted at the first mount) to "Firmware v0.8.3
  SHA-256" and the app's hash in four lines of 16 hex digits, computed by
  the device over its app partition: it reads `3927847b6a84d294
  99f5b632c4187aac 619b5b7939245479 55e804a6513e0dd3`, the release's
  `ESP_IMAGE_SHA256.txt` (the scenario logs what it read). The accept
  button takes it; the pairing window then counts down ("Bowser Wallet N",
  "Open for pairing", the version and the target), and a `/ping` is
  answered with `/new` and the device id.
- `start.inc`: the same to the pairing window, then `lnbits pair`; the
  code on the screen is the host's (`Code: E13AE` with the default seed).
- `new-wallet.wlt`: `/wipe password1` makes a wallet from the RNG; the 24
  words read off the screen (`read-words.inc`: `/seed 1`, then accept for
  each next word) are a valid BIP-39 mnemonic, and the BIP-84 account key
  and the fingerprint `/xpub` reports are that mnemonic's.
- `restore.wlt`: "abandon ×11 about" by `/restore`; the account zpub, the
  fingerprint 73c5da0a and the first receive address, which the device
  derives, compares with the one the host gives and shows, are the
  mnemonic's.
- `passphrase.wlt`: the same wallet unlocked with `/password password1
  TREZOR`; the account key is the mnemonic's with that passphrase.
- `sign-psbt.wlt`: the PSBT of the Jade and Krux scenarios (100 000 sat in,
  60 000 out, 39 000 change, 1 000 fee) in 64-character chunks; "Output 1"
  (the address wrapped after 40 characters, "60 000 sat"), "Output 2" as
  "Change Address" ("39 000 sat") and "Fee: 1 000 sat" are read off the
  review and accepted, `/sign` accepted again; the signed PSBT finalizes
  and its input verifies (`btc psbt`).

The device shows the account key as a QR code too, but upper-cased, for
the QR code's alphanumeric mode (`toggleDatanAndQR`): base58 is
case-sensitive, so what a camera reads there is not the key. The scenarios
read the code and do not check it against the key.

### Matrix

The five scenarios over every release with assets (`wltemu matrix
--scenario scenarios/lnbits-tdisplay/{first-screen,restore,sign-psbt,new-wallet,passphrase}.wlt
--source lnbits --versions all --jobs 2`, 2026-12-15): **19 of 25 pass**,
in 2900 s; with 0.7.1 run again on 2026-12-16 (it boots now), **20 of
25**.

| release | first-screen | restore | passphrase | new-wallet | sign-psbt |
|---|---|---|---|---|---|
| 0.8.3 | pass | pass | pass | pass | pass |
| 0.8.2 | pass | pass | pass | pass | pass |
| 0.8.1 | pass | pass | pass | pass | pass |
| 0.8.0 | pass | pass | pass | pass | **fail**: no chunked PSBT transfer (`/psbt-begin` arrived in 0.8.1; 0.8.0 answers "Unknown command") |
| 0.7.1 | **fail**: the hash is right, the text under it is not 0.8's | **fail** (the address screen) | pass | **fail** (the word pages) | **fail**: no chunked PSBT transfer, as 0.8.0 |

0.7.1 was built for `esp32:esp32:lilygo_t_display`, whose second-stage
bootloader enables QIO and calls a ROM function rsemu does not model
(`esp_rom_spiflash_select_qio_pins`, rsemu#305): the screen stayed blank
until the board answered it (2026-12-16, *The board*). It now boots from
its QIO flash and shows the hash it computes over its app partition,
`ef4b55f287c2525e c5e0bb63125345a6 20ee506fb756a10f ada0b5d6ee89ef29`,
the release's `ESP_IMAGE_SHA256.txt`: the quad reads come back where
ESP-IDF asked. `passphrase.wlt` passes; the other four stop on screens
that differ from 0.8's (the first screen's last line, the word pages'
paging, the restore's address screen) and on 0.8.0's missing
`/psbt-begin` (`wltemu matrix ... --versions 0.7.1`, 2026-12-16, 1 of 5).
The scenarios do not yet carry 0.7.1's screens.
0.8.0 takes "Bowser HWW N" for its pairing title, and derives its keys
with fewer PBKDF2 rounds (a restore in about 15 s of virtual time).

The hash each release's first screen shows, read off the screen, is the
one it publishes in `ESP_IMAGE_SHA256.txt`: `32bbb60d…0c5b` (0.8.0),
`f4569e50…4534` (0.8.1), `69571ca6…a820` (0.8.2), `3927847b…0dd3` (0.8.3),
all 64 digits compared. A scenario takes from 40 s (first-screen) to
about 6 minutes (passphrase: two key derivations) of host time.

## Open questions

- The USB-UART bridge on the T-Display is a CH9102F on recent batches and
  a CP2104 on older ones (LILYGO's README lists drivers for both); the
  schematic in the repository does not name it.
- The CYD and the ESP32-3248S035C: the module and flash size are from
  vendor listings, not from a schematic read here [?].
- The keyboard module's dice-roll wallet creation (`/create`) waits for
  rsemu#300.
- 0.7.1's own screens (first screen, word pages, address screen) are
  not in the scenarios yet; it runs (*Matrix*).
