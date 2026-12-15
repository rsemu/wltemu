# Cardware

Catalog id `cardware`; board `machines/cardware.board` on rsemu's
`stm32h743`; glue `src/wallet/cardware.rs`; the firmware build
`tools/cardware/build.sh`. Scenarios: `scenarios/cardware/`.

Cardware Wallet is a Bitcoin-only air-gapped signer from South Africa
(2025): a 1.8" colour TFT, four buttons, a camera that reads QR codes from
the Cardware phone app and draws entropy for a new seed, and an OPTIGA
Trust M holding the encrypted seed. It is powered from USB-C and has no
data link.

## Provenance

| what | licence | use |
|---|---|---|
| `cardware-wallet/cardware-hardware` (the **firmware**, despite its name: an STM32CubeIDE project) | MIT + Commons Clause | read: its `.ioc` (pins and peripheral settings), `main.h`, the drivers (`ST7735.cpp`, `ov2640.cpp`, `optiga/pal/`) and `main.cpp`'s screens |
| `cardware-wallet/cardware-btc`, `cardware-evm`, `cardware-web-wallet` (the phone and web side) | GPL-3.0 | **never read** (checked by the GitHub API's licence field only). The QR protocol the scenarios speak is the one the firmware parses |
| STM32H743 (RM0433, DS12110), ST7735 (Sitronix datasheet), OV2640 (OmniVision datasheet), OPTIGA Trust M | datasheets | through rsemu's models |

No schematic, BOM, board file or teardown is published (checked
2026-12-16: the organisation's four repositories, the product pages). So
every part is named by the driver the firmware carries for it, and wiring
the pin map alone does not settle carries `[?]`.

The firmware is run, and was read to know the parts, the pins, the
screens and the QR formats; nothing of it is copied here.

## Firmware: built from source

Cardware publishes no image: no GitHub release assets, no download. The
repository has one tag, `v1.0.0` (commit `45c4c13c`, 2025-02-28), and no
makefile (the IDE generates one into the ignored `Debug/`).
`tools/cardware/build.sh [TAG] [OUT_DIR]` is that build with
arm-none-eabi-gcc alone: every source under `Core/`,
`Drivers/STM32H7xx_HAL_Driver/Src/` and `Utilities/` at `-Os` for the
Cortex-M7 with the double-precision FPU, the project's own
`STM32H743VITX_FLASH.ld`, newlib and libstdc++, then `objcopy -O binary`.
It clones the tag into `OUT_DIR/src-TAG` (default `fw/cardware/`,
gitignored), checks the commit, and writes `cardware-TAG.bin` and `.elf`.

```sh
tools/cardware/build.sh v1.0.0          # -> fw/cardware/cardware-v1.0.0.bin
wltemu run cardware fw/cardware/cardware-v1.0.0.bin 6000
```

The build is reproducible for a given compiler: two checkouts at different
paths give the same bytes. With GCC 16.2.1 (Gentoo 16.2.1_p20260926) the
image is 609 732 bytes, SHA-256
`f351eb00408ee65798a69cd181fd4d3cd93003b1287fe5ca034dc8230476d232`.
Another GCC gives other bytes and the same behaviour as far as the
scenarios see. Which compiler and flags Cardware's own release was built
with is not published (*Open questions*).

The image is the flash from `0x08000000`: no bootloader, no header, the
vector table first (initial stack `0x24080000`, the top of the AXI SRAM;
`cardware::is_image` checks that). The core comes out of reset through it,
as on the device. The scenarios name it as `../../fw/cardware/cardware-v1.0.0.bin`
(relative to the scenario); `--image PATH` overrides.

## Hardware

From the `.ioc` and the drivers:

| part | wiring | in the model |
|---|---|---|
| STM32H743VIT6 | LQFP100; 480 MHz from the HSI through PLL1 (no crystal is used) | rsemu `stm32h743` (the LQFP144 description: the same die) |
| ST7735 [?], 128 x 160 TFT | SPI1 one-line bidirectional, transmit only (SCK PA5, SDA PA7), CS PC4, D/C PB0, RESET PC5 | `sitronix.st77xx` `st7735`, normally white; the glass at frame-memory columns 4-131, rows 2-161, fitted upside down [?] (below) |
| OV2640 | DCMI 8-bit (D0-D7 PC6 PC7 PC8 PC9 PE4 PD3 PE5 PE6, PIXCLK PA6, HSYNC PA4, VSYNC PB7), SCCB on I2C1 (PB6, PB9), PWDN PD5, RESET PD6, XCLK from MCO1 on PA8 [?] | `camera.sensor` `ov2640`; the scene is JPEG-encoded by the board (stop-gap, below) |
| OPTIGA Trust M [?] | I2C2 (PB10, PB11) at 0x30, reset PC0 | `infineon.optiga` (rsemu): a factory-fresh part |
| four buttons | PA0-PA3 (BTN_1-BTN_4) | the stop-gap below |
| debug UART | USART1 TX PB14, RX PB15, 115200 8N1 | the MCU file's `usart1` port; the firmware prints its checks there (`Cardware::uart_log`) |
| USB-C | power only: no USB pins are assigned | not modelled |

The ST7735's mounting. The driver sets `MADCTL` = MX|MY (both axes
mirrored, RGB order) and addresses the panel from (0, 0) with no offset
(`ST7735_IS_160X128`: `_colstart = _rowstart = 0`). In the 132 x 162 frame
memory that window lands in columns 4-131 and rows 2-161, back to front.
The picture comes out upright and whole only on glass that covers those
columns and rows and is fitted with its first scanned row at the bottom,
which is how the common 1.8" "red tab" ST7735R modules are built; the
board says so (`col-offset = 4`, `row-offset = 2`, `mount =
"upside-down"`). Unconfirmed against a device [?].

Buttons, by the catalog's labels: `back` (BTN_1), `ok` (BTN_2), `up`
(BTN_3), `down` (BTN_4), named by what the screens do with them.

### Stop-gaps (each goes when rsemu has the fix)

- **The buttons (rsemu#310).** The firmware configures PA0-PA3 as
  push-pull outputs driven low and reads a press as a one in `IDR`: each
  button must close its pin to the supply [?], which on silicon overpowers
  the output stage. rsemu resolves a strong high against a push-pull low as
  low, and an output's `IDR` as its `ODR`, so a wired button is never seen.
  The board sets the pin's output latch (`GPIOA_BSRR`) while a button is
  held, which `IDR` then reads. The firmware never reads `ODR` for those
  pins.
- **The DCMI snapshot (rsemu#312).** The firmware takes each picture as
  `HAL_DCMI_Start_DMA(.., SNAPSHOT, ..)` then at once `HAL_DCMI_Suspend`
  and `HAL_DCMI_Stop`, which clear `CAPTURE` and poll it until it reads
  zero; on the device the snapshot still completes. rsemu's `st.dcmi`
  defers a cleared `CAPTURE` in continuous mode only. A register shim at
  `DCMI_BASE` (`src/wallet/cardware/dcmi.rs`, `cardware.dcmi-snapshot`)
  passes everything through to `st.dcmi` but keeps `CAPTURE` set in such a
  write while a snapshot is armed, so the DCMI ends it itself.
- **The camera's JPEG engine (rsemu#311).** The firmware runs the OV2640
  in JPEG mode only (`OV2640_320x240_JPEG`), and rsemu's sensor sends an
  empty frame in JPEG mode unless the scene already is a JPEG. The board
  encodes the picture in front of the lens (`src/wallet/cardware/jpeg.rs`:
  rsemu's camera scaler to 320 x 240 YCbCr 4:2:2, then T.81 baseline with
  the Annex K tables at quality 50, integer DCT) and shows the sensor that.
  A QR code's frame comes to about 11 KB, inside the firmware's 15 534-byte
  capture buffer. (Checked: the frame reaches the DCMI; what happens next
  waits on rsemu, *Signing* below.)

Not modelled: the camera's XCLK (rsemu's sensor runs on its own clock),
USER_BTN on PD4 (an output the firmware never reads), the supply.

## Timing and input

From power-on the splash (the logo, "CARDWARE") shows while the firmware
initialises the panel, the camera and the OPTIGA and takes one warm-up
frame; a factory-fresh unit reaches its onboarding screen ("Please select
entropy creation method or restore") at 4.4 s of virtual time.

The firmware polls the buttons once a pass of its main loop
(`HAL_Delay(10)` then the screen's handler) and acts on **every** pass
that sees one down, so the main menu moves a row per 10 ms of a held
button. The board's key timing (`Wallet::key_timing`) holds a press 15 ms
(one pass) and waits 250 ms after it, since most handlers redraw and sleep
100-150 ms without looking at the buttons. A press made while a screen is
still drawing is lost, as on the device: scenarios `settle` before the
first press on a new screen.

Emulation speed: the interpreter runs about 4 s of host time per second
of virtual time while the firmware idles, and much more while it redraws
(every pixel is clocked bit by bit over SPI to the panel): a restore,
about 70 presses each redrawing most of the screen, takes 8 to 10 host
minutes. The JIT makes no difference here.

## The OPTIGA's role

The firmware keeps everything in the OPTIGA's application data objects,
unprotected (no Shielded Connection, no access conditions set):
`0xF1D0` the seed's 32 bytes of entropy AES-256-encrypted under the PIN
repeated to 32 bytes, `0xF1D1` = 7 once set up, `0xF1D2`/`0xF1D3` the
BIP-84 account zpub and fingerprint and their length, `0xF1D4`/`0xF1D5`
the first receive address and its length, `0xF1D6` SHA-256 of the PIN,
`0xF1D8` the settings (PIN on start, lock time), `0xF1D9` the attempts
left. A factory-fresh part reads zeros, which the firmware takes for an
unset device. The part's store is in the save state and survives a power
cycle.

## Status

**Runs**, v1.0.0 built with GCC 16.2.1:

| scenario | what it does and checks |
|---|---|
| `first-screen.wlt` | boots to the onboarding screen, read; `down` moves the selection |
| `restore.wlt` | Restore: "abandon" x 23 "art" entered a letter and a word at a time, PIN 1234 set and confirmed, the device asks to be unplugged; a power cycle, the PIN entered, the main menu; ADDRESS: the zpub and first address read off the screen and checked against the words (`btc xpub`, `btc address`) |

## Signing: blocked on rsemu

Signing goes through the camera only: the phone app shows the unsigned
transaction as QR codes, `(i/n)` and a piece of
`base64(unsigned transaction):base64(per input: u16 chain, u16 index,
u64 amount, little-endian)` each (main.cpp, `scan_qr_code_end`,
`combine_psbt`); the device shows each output and the fee, asks for the
PIN, signs every input as P2WPKH under m/84'/0'/0'/chain/index, and shows
the signed transaction as `NN/MM:`-prefixed QR codes of its Base64 (not a
PSBT). The scenario for it is written against that format, and stops at
the camera: no frame reaches quirc, for two reasons in rsemu, both checked
with a debugger's view of the run (2026-12-16):

- **rsemu#314.** The firmware sets the DCMI's `VSPOL` low and leaves the
  OV2640's `COM10` at 0, the usual STM32 and OV2640 set-up, which works on
  hardware; rsemu's sensor holds VSYNC high through the blanking, so the
  DCMI takes the blanking for the picture and captures nothing. With
  `VSPOL` forced to 1 the JPEG comes through.
- **rsemu#313.** The DCMI's DMA stream reads words and writes bytes
  (`PSIZE` word, `MSIZE` byte, FIFO mode); rsemu's stream face does not
  unpack, so the frame buffer gets one byte in four and holds no JPEG.

Neither can be stood in for from the board without rewriting what a DMA
controller or a sensor does, so they wait for rsemu. The JPEG stand-in and
the DCMI snapshot stand-in are in place for when they land, and the same
path serves the video entropy of a new seed.

## Open questions

- The panel: an ST7735 by the driver; which module, its glass offset and
  its mounting are inferred from the driver working unmodified [?].
- The buttons: to the supply rail, or touch pads with push-pull outputs?
  Either overpowers the MCU's output on silicon [?].
- The OPTIGA's version (the library is configured for a Trust M V3) [?].
- How Cardware builds its release image (compiler, flags, `Debug` or
  `Release` configuration): not published.
