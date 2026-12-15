//! Blockstream Jade (docs/wallets/jade.md).
//!
//! Jade (`Blockstream/Jade`, MIT) is an ESP-IDF application on an ESP32
//! (v1.0, v1.1) or an ESP32-S3 (Plus, Core). A board here is rsemu's machine
//! for the SoC, which rsemu describes wired as the Jade board itself
//! (`esp32`: the v1.1, its ST7789, AXP192, camera and jog switch;
//! `esp32s3`: the Plus, its ST7789, camera, SGM7220 and buttons), with the
//! changes another Jade board needs made to its text (`machines/jade-*.board`
//! explains each).
//!
//! **Boot.** Blockstream publishes the app only, zlib-compressed. The flash
//! is laid out as Jade's partition table defines it
//! ([`crate::firmware::jade::flash`]): the table (0x9000 on the ESP32,
//! 0x8000 on the S3), the app in slot `ota_0`, the rest erased. With no second-stage bootloader in the flash,
//! rsemu's boot stand-in maps and starts the app in `ota_0` directly, as
//! ESP-IDF's bootloader would (rsemu's `esp32.boot`).
//!
//! **The host link.** On v1.0 and v1.1 the USB socket reaches UART0 through
//! a CP2104 bridge, and Jade speaks its CBOR RPC on UART0; the bridge is
//! not modelled (a byte pipe in its place), so [`Wallet::usb_send`] and
//! [`Wallet::usb_take`] are UART0's bytes. On the Plus and Core they are the
//! bytes of the CDC-ACM function Jade's TinyUSB presents on the S3's OTG
//! port, which the board's USB host enumerates.
//!
//! **Stop-gaps** for what rsemu does not do yet, each named where it is
//! made: the padding segment at address 0 (rsemu#279, the board files), the
//! RTC registers the bootloader leaves ([`handoff`], rsemu#280), whole
//! FIFO loads on UART0 ([`fill`], rsemu#282), the v1.0's wheel turned
//! in quadrature here (rsemu#283), the ESP32 flash's dual and quad reads
//! re-aligned ([`FlashReadFix`], rsemu#287), and on a production board the
//! eFuses a provisioned unit has ([`provision`], rsemu#288) and the
//! flash-encryption block (rsemu#289, `machines/jade-esp32-production.board`).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_bus::spi::{ChipSelect, Format, Lines, MemoryArray, SpiBus, SpiSlave};
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::host::chardev::{CharPort, ports};
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_cpu_xtensa::Cpu;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_esp32::boot::Boot;
use rsemu_dev_periph::camera::scene::{self, Scene};
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};

use super::{CameraImage, EntropyCount, Frame, InputEvent, Wallet};
use crate::board::Edit;
use crate::catalog::{Input, Model};
use crate::drive::jade::Cbor;
use crate::firmware::Image;
use crate::firmware::jade::{self as fw, Chip, JadeImage};
use crate::wallet::usb::{FRAME_NS, UsbHost};
use crate::{Error, Result};

/// The scene the board's camera looks at (rsemu's `camera.sensor` default).
const CAMERA: &str = "camera";

/// One Jade board.
struct BoardSpec {
    /// The `BOARD_TYPE` its firmware reports (`JADE_V1.1`).
    board_type: &'static str,
    /// The SoC.
    chip: Chip,
    /// rsemu's machine for the SoC.
    machine: &'static str,
    /// The flash size, bytes.
    flash: usize,
    /// The catalog's button labels and the names rsemu's keypad gives them.
    keys: &'static [(&'static str, &'static str)],
    /// The board fragment (`machines/jade-*.board`): spliced in before the
    /// machine's closing brace.
    fragment: &'static str,
    /// Changes to the machine's own statements.
    edits: &'static [Edit],
    /// The board has a camera.
    camera: bool,
    /// The host link: the character port the CBOR RPC runs on (UART0,
    /// `console`), or `usb`: the OTG port, where Jade's TinyUSB presents a
    /// CDC-ACM serial function.
    link: &'static str,
    /// The host link is a UART that needs [`fill`] (rsemu#282).
    fifo_stopgap: bool,
}

/// The ESP32 boards' flash part moves to its own bus, behind
/// [`FlashReadFix`] (rsemu#287).
const FLASH_BUS_EDIT: Edit = Edit {
    find: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash\", cs = 0, image = \"flash\" }\n",
    replace: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash-part\", cs = 0, image = \"flash\" }\n",
    why: "the flash part sits behind the read-address stop-gap (rsemu#287)",
};

/// rsemu's `esp32` as it is: the v1.1 board.
const V1_1: BoardSpec = BoardSpec {
    board_type: "JADE_V1.1",
    chip: Chip::Esp32,
    machine: "esp32",
    flash: 4 << 20,
    keys: &[
        ("left", "left"),
        ("right", "right"),
        ("wheel", "press"),
        ("front", "key1"),
    ],
    fragment: include_str!("../../machines/jade-v1-1.board"),
    edits: &[FLASH_BUS_EDIT],
    camera: true,
    link: "console",
    fifo_stopgap: true,
};

/// rsemu's `esp32s3` as it is: the Plus.
const PLUS: BoardSpec = BoardSpec {
    board_type: "JADE_V2",
    chip: Chip::Esp32S3,
    machine: "esp32s3",
    flash: 8 << 20,
    keys: &[("left", "left"), ("right", "right"), ("front", "press")],
    fragment: include_str!("../../machines/jade-plus.board"),
    edits: &[],
    camera: true,
    link: "usb",
    fifo_stopgap: false,
};

/// rsemu's `esp32` rewired as the v1.0: the panel's D/C on GPIO 12, the
/// wheel's contacts on 37 and 38, its push on 33, the front button on 21
/// (machines/jade-v1.board).
const V1_0: BoardSpec = BoardSpec {
    board_type: "JADE",
    chip: Chip::Esp32,
    machine: "esp32",
    flash: 4 << 20,
    keys: &[("wheel", "wheel-push"), ("front", "front")],
    fragment: include_str!("../../machines/jade-v1.board"),
    edits: &[
        FLASH_BUS_EDIT,
        Edit {
            find: "  wire gpio.out13 -> tft.dc\n",
            replace: "  wire gpio.out12 -> tft.dc\n",
            why: "the v1.0's panel D/C is GPIO 12",
        },
        Edit {
            find: "    layout = \"left,right,press,key1\"\n",
            replace: "    layout = \"wheel-a,wheel-b,wheel-push,front\"\n",
            why: "the v1.0's inputs: a wheel and the front button",
        },
        Edit {
            find: "  wire buttons.col1 -> gpio.in39 { pull = \"up\" }   # wheel: forward\n",
            replace: "  wire buttons.col1 -> gpio.in38 { pull = \"up\" }   # wheel: contact B\n",
            why: "the v1.0's wheel contact B is GPIO 38",
        },
        Edit {
            find: "  wire buttons.col2 -> gpio.in38 { pull = \"up\" }   # wheel push\n",
            replace: "  wire buttons.col2 -> gpio.in33 { pull = \"up\" }   # wheel push\n",
            why: "the v1.0's wheel push is GPIO 33",
        },
        Edit {
            find: "  wire buttons.col3 -> gpio.in33 { pull = \"up\" }   # front button\n",
            replace: "  wire buttons.col3 -> gpio.in21 { pull = \"up\" }   # front button\n",
            why: "the v1.0's front button is GPIO 21",
        },
    ],
    camera: true,
    link: "console",
    fifo_stopgap: true,
};

/// A detent of the v1.0's wheel, as its two contacts close and open
/// (`wheel-a`, `wheel-b`, pulled up, closed to ground): one full quadrature
/// cycle, B leading A one way and A leading B the other (Panasonic
/// EVQWKA001; the full-step table of Jade's `esp32-rotary-encoder`
/// component reads it), each change `WHEEL_STEP_NS` after the last.
const WHEEL_FORWARD: [(&str, bool); 4] = [
    ("wheel-a", true),
    ("wheel-b", true),
    ("wheel-a", false),
    ("wheel-b", false),
];
const WHEEL_BACK: [(&str, bool); 4] = [
    ("wheel-b", true),
    ("wheel-a", true),
    ("wheel-b", false),
    ("wheel-a", false),
];
/// 2 ms between contact changes: a detent in 6 ms, as a finger turns it.
const WHEEL_STEP_NS: u64 = 2_000_000;

/// rsemu's `esp32s3` without the camera: the Core.
const CORE: BoardSpec = BoardSpec {
    board_type: "JADE_V2C",
    chip: Chip::Esp32S3,
    machine: "esp32s3",
    flash: 8 << 20,
    keys: &[("left", "left"), ("right", "right"), ("front", "press")],
    fragment: include_str!("../../machines/jade-core.board"),
    edits: &[Edit {
        find: "  object camsensor \"camera.sensor\" { model = camera, bus = \"i2c1\", port = \"dvp0\" }\n",
        replace: "",
        why: "the Jade Core has no camera",
    }],
    camera: false,
    link: "usb",
    fifo_stopgap: false,
};

fn spec(model: &Model) -> Result<&'static BoardSpec> {
    match model.internal {
        "jade" => Ok(&V1_0),
        "jade1.1" => Ok(&V1_1),
        "jade2.0" => Ok(&PLUS),
        "jade2.0c" => Ok(&CORE),
        _ => Err(Error::Unimplemented("this Jade board")),
    }
}

pub(crate) fn open(
    model: &'static Model,
    image: Image,
    seed: Option<u64>,
) -> Result<Box<dyn Wallet>> {
    let Image::Jade(img) = image else {
        return Err(Error::WrongModel);
    };
    Ok(Box::new(Jade::build(model, &img, seed)?))
}

/// [`crate::wallet::open`] for a Jade, keeping the concrete type.
pub fn open_board(id: &str, bytes: &[u8]) -> Result<Jade> {
    let model = crate::catalog::model(id).ok_or(Error::UnknownModel)?;
    let Image::Jade(img) = crate::firmware::identify(bytes)? else {
        return Err(Error::WrongModel);
    };
    Jade::build(model, &img, None)
}

/// Stop-gap for the second-stage bootloader the flash does not have: the
/// RTC registers ESP-IDF's bootloader leaves for the app.
///
/// `rtc_clk_init`, which the bootloader runs, records the crystal and the
/// APB frequency in RTC_CNTL's retention registers (`RTC_XTAL_FREQ_REG` is
/// STORE4, `RTC_APB_FREQ_REG` STORE5; each value as its low half-word
/// repeated in the high one, the APB frequency in units of 4096 Hz). The app
/// does not run it again and reads them back: with them blank, Jade's
/// `esp_timer` start-up asserts (`timer_ll_set_lact_clock_prescale`,
/// `divider>=2`) and the panic handler overflows its stack. rsemu's boot
/// stand-in boots the app directly and leaves them blank (rsemu#280;
/// docs/wallets/jade.md), so the board writes what the bootloader would: a
/// 40 MHz crystal (X1 in the v1.0 BoM, "CRYSTAL,40Mhz") and the 80 MHz APB.
/// The registers' addresses are the ESP32 TRM's RTC_CNTL register summary
/// (0x3FF4_80B0, 0x3FF4_80B4); the encoding is ESP-IDF's `rtc_clk.c`
/// (Apache-2.0), read as data. The S3 app needs none of it.
fn handoff(machine: &Machine, chip: Chip) -> Result<()> {
    use rsemu_core::space::MemAttrs;
    use rsemu_core::value::Width;
    let rtc: u64 = match chip {
        Chip::Esp32 => 0x3ff4_8000,
        Chip::Esp32S3 => return Ok(()),
    };
    let reg = |v: u32| u64::from((v & 0xffff) | (v << 16));
    let mem = machine
        .space("mem")
        .ok_or(Error::Unimplemented("the machine has no `mem` space"))?;
    for (off, v) in [(0xb0, reg(40)), (0xb4, reg(80_000_000 >> 12))] {
        mem.write(rtc + off, Width::U32, v, MemAttrs::DEFAULT)
            .map_err(|e| Error::Emulator(alloc::format!("RTC_CNTL {off:#x}: {e}")))?;
    }
    Ok(())
}

/// Stop-gap for rsemu#287: the ESP32 flash part's dual and quad reads, with
/// their address put back where ESP-IDF meant it.
///
/// ESP-IDF reads an ESP32's flash in DIO or QIO mode (`BBh`, `EBh`) with a
/// 28-bit address phase, the 24-bit address and the first four of the
/// read's mode bits (`hal/spi_flash_hal_common.inc`: "On ESP32 (QIO) ...
/// addr_bitlen: 24 + 4 = 28"; ESP-IDF v5.5, Apache-2.0). rsemu's SPI1 sends
/// those 28 bits as four bytes taken from bit 31 down rather than from bit
/// 27, so the part sees the address shifted right by four bits: every
/// `esp_flash_read` (NVS, all of it) reads a sixteenth of the way into the
/// flash, while page programs and the cache land where they should. NVS
/// then finds each item it wrote unreadable and erases it; Jade loses its
/// settings and, its idle timeout reading as 0, dims the screen at each
/// one-minute idle check, so that the next button press only wakes it
/// (docs/wallets/jade.md, *Input*).
///
/// The board moves the `flash.spinor` to a bus of its own (`flash-part`,
/// [`FLASH_BUS_EDIT`]) and puts this on the controllers' bus in its place:
/// every frame goes through unchanged, except a `BBh`/`EBh` read's four
/// address bytes, which are re-cut from the 28-bit value the controller
/// meant (`A[23:0]` and a mode byte of ones, which keeps the part out of
/// continuous-read mode, as ESP-IDF intends). The mapping side
/// ([`SpiSlave::memory`]) is the part's own. Tied to rsemu-dev-esp32 0.2.3:
/// a release that fixes rsemu#287 sends the right bytes, which this would
/// then shift, so it goes when that is taken.
struct FlashReadFix {
    part: Arc<SpiBus>,
    state: Mutex<ReadFixState>,
}

/// Where a frame through [`FlashReadFix`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadFixPhase {
    /// The first byte: the command.
    Command,
    /// A dual or quad read's address bytes, held back.
    Address,
    /// Everything else goes straight through.
    Through,
}

#[derive(Debug)]
struct ReadFixState {
    phase: ReadFixPhase,
    addr: [u8; 4],
    held: usize,
    lines: Lines,
}

impl core::fmt::Debug for FlashReadFix {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FlashReadFix").finish_non_exhaustive()
    }
}

impl FlashReadFix {
    fn new(part: Arc<SpiBus>) -> FlashReadFix {
        FlashReadFix {
            part,
            state: Mutex::with_rank(
                LockRank::DEVICE,
                ReadFixState {
                    phase: ReadFixPhase::Command,
                    addr: [0; 4],
                    held: 0,
                    lines: Lines::SINGLE,
                },
            ),
        }
    }

    fn inner(&self) -> Option<Arc<dyn SpiSlave>> {
        self.part.slave(ChipSelect(0))
    }

    /// The address bytes the part should have had, from the four the
    /// controller sent: the 28-bit phase's value, right-aligned.
    fn realign(sent: [u8; 4]) -> [u8; 4] {
        let a = u32::from_be_bytes(sent) >> 4;
        [(a >> 16) as u8, (a >> 8) as u8, a as u8, 0xff]
    }
}

impl SpiSlave for FlashReadFix {
    fn format(&self) -> Format {
        self.inner().map_or(Format::DEFAULT, |p| p.format())
    }

    fn select(&self, selected: bool) {
        let Some(part) = self.inner() else {
            return;
        };
        if !selected {
            // A frame cut short in its address: what was held goes on as sent.
            let (held, addr, lines) = {
                let mut s = self.state.lock();
                let r = (s.held, s.addr, s.lines);
                s.held = 0;
                s.phase = ReadFixPhase::Command;
                r
            };
            for &b in &addr[..held] {
                part.transfer_wide(u32::from(b), lines);
            }
        } else {
            let mut s = self.state.lock();
            s.phase = ReadFixPhase::Command;
            s.held = 0;
        }
        part.select(selected);
    }

    fn transfer(&self, mosi: u32) -> u32 {
        self.transfer_wide(mosi, Lines::SINGLE)
    }

    fn transfer_wide(&self, mosi: u32, lines: Lines) -> u32 {
        let Some(part) = self.inner() else {
            return u32::MAX;
        };
        let release = {
            let mut s = self.state.lock();
            match s.phase {
                ReadFixPhase::Command => {
                    s.phase = if matches!(mosi & 0xff, 0xbb | 0xeb) {
                        ReadFixPhase::Address
                    } else {
                        ReadFixPhase::Through
                    };
                    None
                }
                ReadFixPhase::Address => {
                    let at = s.held;
                    s.addr[at] = mosi as u8;
                    s.held += 1;
                    s.lines = lines;
                    if s.held < 4 {
                        // The controller ignores what comes back in the
                        // address phase.
                        return u32::MAX;
                    }
                    s.held = 0;
                    s.phase = ReadFixPhase::Through;
                    Some(FlashReadFix::realign(s.addr))
                }
                ReadFixPhase::Through => None,
            }
        };
        match release {
            Some(bytes) => {
                let mut last = u32::MAX;
                for b in bytes {
                    last = part.transfer_wide(u32::from(b), lines);
                }
                last
            }
            None => part.transfer_wide(mosi, lines),
        }
    }

    fn peek(&self) -> u32 {
        self.inner().map_or(u32::MAX, |p| p.peek())
    }

    fn memory(&self) -> Option<MemoryArray> {
        self.inner().and_then(|p| p.memory())
    }

    fn seen_only_through_master(&self) -> bool {
        self.inner().is_some_and(|p| p.seen_only_through_master())
    }
}

/// The ESP32 production board's addition (a signed image only).
const ESP32_PRODUCTION: &str = include_str!("../../machines/jade-esp32-production.board");

/// The eFuses of a provisioned production Jade v1.0 / v1.1 beyond the
/// flash-encryption and secure-boot keys rsemu mints (its `flash-encryption`
/// and `secure-boot` parameters): what ESP-IDF's bootloader burns on the
/// first boot of a release-mode, Secure Boot V2 unit
/// (`bootloader_support`: `esp_flash_encryption_enable_secure_features`,
/// `esp_flash_encryption_set_release_mode`,
/// `esp_secure_boot_enable_secure_features`; ESP-IDF v5.5, Apache-2.0,
/// read as data), as BLOCK0 words 0 and 6 (bit positions from ESP-IDF's
/// `efuse/esp32/esp_efuse_table.csv`).
///
/// Word 0: `WR_DIS` bit 0 (`EFUSE_RD_DISABLE`) and bit 3 (`DIS_CACHE`),
/// `FLASH_CRYPT_CNT` at its maximum, 0x7F (bits 20-26: release mode; seven
/// bits set, an odd count, so encryption stays on), `UART_DOWNLOAD_DIS`
/// (bit 27). Word 6: `CONSOLE_DEBUG_DISABLE` (bit 2), `JTAG_DISABLE` (6),
/// `DISABLE_DL_ENCRYPT` (7), `DISABLE_DL_DECRYPT` (8), `DISABLE_DL_CACHE` (9).
const ESP32_PRODUCTION_FUSES: [(usize, u32); 2] = [
    (0, (1 << 0) | (1 << 3) | (0x7f << 20) | (1 << 27)),
    (6, (1 << 2) | (1 << 6) | (1 << 7) | (1 << 8) | (1 << 9)),
];

/// Stop-gap: burn [`ESP32_PRODUCTION_FUSES`] before the firmware starts, so
/// it finds a provisioned unit and burns nothing itself.
///
/// The app's own start-up would burn the missing bits (ESP-IDF's
/// `init_efuse`: `esp_flash_encryption_init_checks`, then
/// `esp_efuse_disable_rom_download_mode` for Jade's
/// `CONFIG_SECURE_DISABLE_ROM_DL_MODE`), and fails: rsemu's eFuse
/// controller has the two `EFUSE_CONF` opcodes the wrong way round (ESP-IDF
/// `soc/esp32/include/soc/efuse_defs.h`: `EFUSE_WRITE_OP_CODE` 0x5A5A,
/// `EFUSE_READ_OP_CODE` 0x5AA5; the ESP32 TRM's eFuse Controller chapter,
/// *Programming* and *Software Reading*), so a burn changes
/// nothing, ESP-IDF's check of the written data fails, `init_efuse`
/// returns `ESP_FAIL` and start-up aborts before the scheduler runs
/// (rsemu#288; docs/wallets/jade.md, *Production images*).
///
/// The burn goes through the controller as firmware would: the write
/// registers (BLOCK0's at 0x3FF5_A01C), then the program command under
/// both opcodes, then the read command under both, so it holds whichever
/// way rsemu reads them. A program only ever sets bits.
fn provision(machine: &Machine, chip: Chip) -> Result<()> {
    use rsemu_core::space::MemAttrs;
    use rsemu_core::value::Width;
    const EFUSE: u64 = 0x3ff5_a000;
    const WDATA0: u64 = 0x1c;
    const CONF: u64 = 0xfc;
    const CMD: u64 = 0x104;
    if chip != Chip::Esp32 {
        return Ok(());
    }
    let mem = machine
        .space("mem")
        .ok_or(Error::Unimplemented("the machine has no `mem` space"))?;
    let w = |off: u64, v: u32| {
        mem.write(EFUSE + off, Width::U32, u64::from(v), MemAttrs::DEFAULT)
            .map_err(|e| Error::Emulator(alloc::format!("eFuse {off:#x}: {e}")))
    };
    for (word, bits) in ESP32_PRODUCTION_FUSES {
        w(WDATA0 + 4 * word as u64, bits)?;
    }
    for op in [0x5aa5, 0x5a5a] {
        w(CONF, op)?;
        w(CMD, 2)?;
    }
    for (word, _) in ESP32_PRODUCTION_FUSES {
        w(WDATA0 + 4 * word as u64, 0)?;
    }
    for op in [0x5a5a, 0x5aa5] {
        w(CONF, op)?;
        w(CMD, 1)?;
    }
    Ok(())
}

/// `glass` (W x H, RGBA) turned a quarter to the left into `out` (H x W):
/// the glass's right column becomes the top row.
fn rotate_left(glass: &Surface, out: &mut Vec<u8>) {
    let (w, h) = (glass.width() as usize, glass.height() as usize);
    let src = glass.pixels();
    out.resize(w * h * 4, 0);
    for y in 0..h {
        for x in 0..w {
            // Glass (x, y) lands at (y, w - 1 - x) of the H-wide picture.
            let (nx, ny) = (y, w - 1 - x);
            let d = (ny * h + nx) * 4;
            let s = (y * w + x) * 4;
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
}

/// The UART FIFO's depth (ESP32 TRM v5.9 §13.3.3: 128 bytes).
const FIFO: usize = 128;

/// Stop-gap for rsemu#282 (rsemu's UART does not keep `MEM_RX_STATUS`, so
/// ESP-IDF's driver reads a whole 128-byte FIFO load whenever any byte is
/// in it, and the zeros past the request break the next one): `burst`
/// filled to a whole number of FIFO loads with `ping` requests (Jade
/// answers them at once, `main/wire.c`), whose replies [`is_filler_reply`]
/// recognises and the board drops. A request of `{"id": "p", "method":
/// "ping", "params": h'..'}` is 26 bytes and more, so a load whose last
/// part is shorter takes one more load.
fn fill(burst: &mut Vec<u8>) {
    let mut room = burst.len().next_multiple_of(FIFO) - burst.len();
    if room > 0 && room < 26 {
        room += FIFO;
    }
    while room > 0 {
        // A filler of at most 282 bytes (255 bytes of params), at least 26.
        let take = if room > 282 {
            (room - 26).min(256)
        } else {
            room
        };
        let n = filler(take);
        debug_assert_eq!(n.len(), take);
        burst.extend_from_slice(&n);
        room -= take;
    }
}

/// A `ping` request exactly `len` (26 to 282) bytes long.
fn filler(len: usize) -> Vec<u8> {
    let make = |id: &str, n: usize| {
        Cbor::Map(alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text(id.into())),
            (Cbor::Text("method".into()), Cbor::Text("ping".into())),
            (Cbor::Text("params".into()), Cbor::Bytes(alloc::vec![0; n])),
        ])
        .encode()
    };
    // 25 bytes and a one-byte length header up to 23 bytes of params, a
    // two-byte one from 24: 26..=48, then 51..=282; 49 and 50 by a longer id.
    for id in ["p", "pp", "ppp"] {
        let base = make(id, 0).len();
        for n in [len.saturating_sub(base), len.saturating_sub(base + 1)] {
            let e = make(id, n);
            if e.len() == len {
                return e;
            }
        }
    }
    make("p", 0)
}

/// Whether a reply answers a [`filler`].
fn is_filler_reply(item: &Cbor) -> bool {
    matches!(item.get("id"), Some(Cbor::Text(t)) if t.bytes().all(|b| b == b'p'))
}

/// The save state's board section (`Wallet::save_board`).
const STATE_TAG: &str = "jade/1";

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

/// A running Jade.
pub struct Jade {
    model: &'static Model,
    board: &'static BoardSpec,
    machine: Machine,
    cores: Vec<Arc<Cpu>>,
    boot: Arc<Boot>,
    panel: PanelScanout,
    surface: Surface,
    /// The picture as the user sees it: the glass turned a quarter to the
    /// left (Jade drives the panel in landscape: `CONFIG_DCS_ADDRESS_MODE_
    /// SWAP_XY_SELECTED` and `MIRROR_X`, `main/Kconfig.projbuild`), RGBA.
    screen: Vec<u8>,
    seen: u64,
    generation: u64,
    keys: Arc<Keys>,
    scene: Option<Arc<Scene>>,
    link: Option<Arc<CharPort>>,
    /// The USB host on a board whose link is its OTG port.
    usb: Option<UsbHost>,
    /// UART0 when it is not the host link (the Plus and Core): what the
    /// firmware printed there lately (a panic's report), for [`Wallet::diag`].
    console: Option<Arc<CharPort>>,
    log: Vec<u8>,
    /// The v1.0 wheel's contact changes still to come: (virtual ns, key,
    /// closed).
    wheel: alloc::collections::VecDeque<(u64, &'static str, bool)>,
    /// What came from the device and the host has not taken.
    rx: Vec<u8>,
    /// Host bytes not yet a whole request (the FIFO stop-gap, [`fill`]).
    tx: Vec<u8>,
    /// Device bytes not yet a whole reply (the FIFO stop-gap).
    from_device: Vec<u8>,
}

impl core::fmt::Debug for Jade {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Jade")
            .field("model", &self.model.id)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Jade {
    fn build(model: &'static Model, img: &JadeImage, seed: Option<u64>) -> Result<Jade> {
        let board = spec(model)?;
        if img.chip != board.chip {
            return Err(Error::WrongModel);
        }
        if img.board.is_some_and(|b| b != board.board_type) {
            return Err(Error::WrongModel);
        }
        let flash = fw::flash(img, board.flash)?;

        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(board.machine).ok_or(Error::Unimplemented(
            "rsemu was built without the ESP32 machines",
        ))?;
        // A release image runs on a production board: the ESP32's adds the
        // flash-encryption block's stand-in (machines/jade-esp32-production.board).
        let fragment = if img.signed && board.chip == Chip::Esp32 {
            alloc::format!("{}{}", board.fragment, ESP32_PRODUCTION)
        } else {
            String::from(board.fragment)
        };
        let source = crate::board::compose_with(entry.source, board.edits, model.id, &fragment)?;

        let captured: Arc<Captured<Cpu>> = Arc::new(Captured::new());
        let kept = Arc::clone(&captured);
        let registry = cat.registry().clone();
        let mut bindings = cat.bindings().clone();
        bindings.replace("cpu.xtensa", move |props| {
            let cpu = Arc::new(Cpu::from_props(props)?);
            kept.push(&cpu);
            Ok(cpu)
        });
        let boot_slot: Arc<Captured<Boot>> = Arc::new(Captured::new());
        let kept = Arc::clone(&boot_slot);
        bindings.replace("esp32.boot", move |props| {
            let b = Arc::new(Boot::new(props)?);
            kept.push(&b);
            Ok(b)
        });
        let mut options = BuildOptions::new()
            .with_classes(cat.classes().clone())
            .with_bindings(bindings)
            .with_includes(cat.includes());
        options.realize.media.insert("flash", flash);
        let params = &mut options.resolve.params;
        params.push((
            String::from("app-offset"),
            alloc::format!("{:#x}", fw::app_offset(board.chip)),
        ));
        // A release image is built for a production Jade, whose eFuses
        // enable flash encryption and secure boot: its startup checks that
        // they are (ESP-IDF's `esp_flash_encryption_init_checks`). rsemu
        // burns them as data; the flash stays plaintext, as the encrypted
        // flash reads through the cache (docs/wallets/jade.md).
        if img.signed {
            params.push((String::from("flash-encryption"), String::from("true")));
            params.push((String::from("secure-boot"), String::from("true")));
        }
        // The machine seed: the eFuses' MAC and the RNG's stream derive
        // from it (rsemu's `seed` parameter).
        if let Some(s) = seed {
            params.push((String::from("seed"), alloc::format!("{s}")));
        }
        capture::install(&mut options).map_err(rs)?;
        if board.chip == Chip::Esp32 {
            // The flash part behind the read-address stop-gap (rsemu#287).
            let part =
                rsemu_bus::spi::buses::open(&options.realize.hosts, "flash-part").map_err(rs)?;
            let flash = rsemu_bus::spi::buses::open(&options.realize.hosts, "flash").map_err(rs)?;
            flash
                .attach(ChipSelect(0), Arc::new(FlashReadFix::new(part)))
                .map_err(rs)?;
        }
        let keys = keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?;
        let scene = if board.camera {
            Some(scene::open(&options.realize.hosts, CAMERA).map_err(rs)?)
        } else {
            None
        };
        let (link, usb) = if board.link == "usb" {
            let bus = rsemu_bus::usb::buses::open(&options.realize.hosts, "usb", 1).map_err(rs)?;
            // The CDC data interface (class 0x0A, CDC 1.2 §4.5): its bulk
            // endpoints carry the serial bytes.
            (None, Some(UsbHost::with_class(bus, 0x0A)))
        } else {
            (
                Some(ports::open(&options.realize.hosts, board.link).map_err(rs)?),
                None,
            )
        };
        // UART0, where a board's link is elsewhere: what the firmware
        // prints there (a panic's report).
        let console = if board.link == "console" {
            None
        } else {
            Some(ports::open(&options.realize.hosts, "console").map_err(rs)?)
        };

        let machine =
            rsemu_core::machine::build(model.id, &source, &registry, &options).map_err(rs)?;
        handoff(&machine, board.chip)?;
        if img.signed {
            provision(&machine, board.chip)?;
        }
        let cores = captured.all();
        let boot = boot_slot
            .all()
            .pop()
            .ok_or(Error::Unimplemented("the machine has no boot stand-in"))?;
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let mut j = Jade {
            model,
            board,
            machine,
            cores,
            boot,
            panel,
            surface,
            screen: Vec::new(),
            seen: u64::MAX,
            generation: 0,
            keys,
            scene,
            link,
            usb,
            console,
            log: Vec::new(),
            wheel: Default::default(),
            rx: Vec::new(),
            tx: Vec::new(),
            from_device: Vec::new(),
        };
        j.refresh();
        Ok(j)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            rotate_left(&self.surface, &mut self.screen);
            self.generation += 1;
        }
        if let Some(c) = &self.console {
            c.drain_into(&mut self.log);
            if self.log.len() > 4096 {
                let cut = self.log.len() - 4096;
                self.log.drain(..cut);
            }
        }
        if let Some(u) = &mut self.usb {
            self.rx.append(&mut u.received);
        } else if let Some(link) = &self.link
            && self.board.fifo_stopgap
        {
            link.drain_into(&mut self.from_device);
            // Whole replies, the fillers' dropped.
            while let Ok(Some((item, n))) = Cbor::decode(&self.from_device) {
                if !is_filler_reply(&item) {
                    self.rx.extend_from_slice(&self.from_device[..n]);
                }
                self.from_device.drain(..n);
            }
        } else if let Some(link) = &self.link {
            link.drain_into(&mut self.rx);
        }
    }

    /// Core `n` (0 the PRO CPU, 1 the APP CPU), for a debugger: its
    /// registers, and single steps outside the scheduler (bring-up only:
    /// time does not pass for the rest of the board).
    pub fn core(&self, n: usize) -> Option<&Arc<Cpu>> {
        self.cores.get(n)
    }

    /// What the firmware printed on UART0 lately, on a board whose host
    /// link is elsewhere (empty on the v1 boards, where UART0 is the link).
    pub fn console(&self) -> &[u8] {
        &self.log
    }

    /// A debugger's read of a 32-bit word of the SoC's address space (no
    /// side effects). `None` where nothing answers.
    pub fn peek32(&self, addr: u64) -> Option<u32> {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem")?;
        mem.read(addr, Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }
}

impl Wallet for Jade {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        // The wheel's contact changes fall where they are due.
        let end = self.machine.now().as_nanos() + ns;
        while let Some(&(at, key, closed)) = self.wheel.front() {
            if at > end {
                break;
            }
            let now = self.machine.now().as_nanos();
            if at > now {
                self.machine
                    .run_for(GlobalTime::from_nanos(at - now))
                    .map_err(rs)?;
            }
            self.keys.press(key, closed);
            self.wheel.pop_front();
        }
        let mut now = self.machine.now().as_nanos();
        if let Some(u) = &mut self.usb {
            // The host's 1 ms frames (USB 2.0 §8.4.3.1).
            while now < end {
                let step = (end - now).min(FRAME_NS);
                self.machine
                    .run_for(GlobalTime::from_nanos(step))
                    .map_err(rs)?;
                u.frame();
                now += step;
            }
            self.refresh();
            return Ok(());
        }
        let r = self
            .machine
            .run_for(GlobalTime::from_nanos(end.saturating_sub(now)))
            .map_err(rs);
        self.refresh();
        r
    }

    fn usb_ready(&self) -> bool {
        self.usb.as_ref().is_none_or(UsbHost::ready)
    }

    fn usb_configuration(&self) -> Vec<u8> {
        self.usb
            .as_ref()
            .map(|u| u.configuration().to_vec())
            .unwrap_or_default()
    }

    fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.surface.height() as u16,
            height: self.surface.width() as u16,
            rgba: &self.screen,
            generation: self.generation,
        }
    }

    fn input(&mut self, ev: InputEvent) {
        let InputEvent::Button { index, down } = ev else {
            return;
        };
        let labels = match self.model.input.first() {
            Some(Input::Buttons(l)) => *l,
            _ => return,
        };
        let Some(name) = labels.get(usize::from(index)) else {
            return;
        };
        // The v1.0's wheel: a press turns it a detent.
        let turn = match *name {
            "wheel-right" => Some(&WHEEL_FORWARD),
            "wheel-left" => Some(&WHEEL_BACK),
            _ => None,
        };
        if let Some(seq) = turn {
            if down {
                let start = self
                    .wheel
                    .back()
                    .map_or(self.machine.now().as_nanos(), |w| w.0);
                for (i, &(key, closed)) in seq.iter().enumerate() {
                    self.wheel
                        .push_back((start + (i as u64 + 1) * WHEEL_STEP_NS, key, closed));
                }
            }
            return;
        }
        if let Some((_, key)) = self.board.keys.iter().find(|(l, _)| l == name) {
            self.keys.press(key, down);
        }
    }

    fn camera(&mut self, image: Option<CameraImage>) -> Result<()> {
        match &self.scene {
            Some(s) => {
                s.show(image.map(CameraImage::into_rsemu));
                Ok(())
            }
            None => Err(Error::Unimplemented("a camera on this board")),
        }
    }

    fn diag(&self) -> String {
        let mut s = String::new();
        for (i, c) in self.cores.iter().enumerate() {
            // EXCCAUSE, EPC1, EXCVADDR and DEPC (Xtensa ISA RM, Table 5-1
            // special register numbers 232, 177, 238, 192).
            let sr = |n| c.sr(n).unwrap_or(0);
            s += &alloc::format!(
                "cpu{i} pc={:#010x} a0={:#010x} sp={:#010x} exccause={} epc1={:#010x} excvaddr={:#010x} depc={:#010x} {}",
                c.pc(),
                c.a(0),
                c.a(1),
                sr(232),
                sr(177),
                sr(238),
                sr(192),
                if c.is_waiting() { "waiti " } else { "" }
            );
        }
        let tail = self.log.rsplit(|&b| b == b'\n').find(|l| !l.is_empty());
        if let Some(line) = tail {
            s += &alloc::format!("console: {:?} ", String::from_utf8_lossy(line));
        }
        if let Some(link) = &self.link {
            let waiting = link.pending_input();
            if waiting > 0 {
                s += &alloc::format!("link: {waiting} bytes not read yet ");
            }
        }
        if let Some(u) = &self.usb {
            s += &u.describe();
        }
        if let Some(e) = self.boot.last_error() {
            s += &alloc::format!("boot: {e} ");
        }
        for d in self.boot.rom_diagnostics().iter().rev().take(3) {
            s += &alloc::format!("rom: {d} ");
        }
        s
    }

    fn entropy(&self) -> Vec<EntropyCount> {
        // rsemu's `esp32.rng` exports no meter yet.
        self.model
            .entropy_sources()
            .map(|_| EntropyCount::default())
            .collect()
    }

    fn usb_take(&mut self) -> Box<[u8]> {
        core::mem::take(&mut self.rx).into_boxed_slice()
    }

    fn usb_send(&mut self, data: &[u8]) {
        if let Some(u) = &mut self.usb {
            for chunk in data.chunks(64) {
                u.outgoing.push(chunk.to_vec());
            }
            return;
        }
        let Some(link) = &self.link else {
            return;
        };
        if !self.board.fifo_stopgap {
            link.feed(data);
            return;
        }
        // Whole requests, each burst filled to whole FIFO loads.
        self.tx.extend_from_slice(data);
        let mut whole = 0;
        while let Ok(Some((_, n))) = Cbor::decode(&self.tx[whole..]) {
            whole += n;
        }
        if whole == 0 && self.tx.len() < 4096 {
            return;
        }
        let whole = if whole == 0 { self.tx.len() } else { whole };
        let mut burst: Vec<u8> = self.tx.drain(..whole).collect();
        fill(&mut burst);
        link.feed(&burst);
    }

    /// The machine: both cores, RAM, the flash with what the firmware
    /// wrote (NVS), the panel, the camera, the keys.
    fn save_board(&self) -> Result<Vec<u8>> {
        crate::wallet::state::board_section(STATE_TAG, &self.machine, |w| match &self.usb {
            Some(u) => u.save(w),
            None => Ok(()),
        })
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        let usb = &mut self.usb;
        crate::wallet::state::load_board_section(
            STATE_TAG,
            bytes,
            &mut self.machine,
            |r| match usb {
                Some(u) => u.load(r),
                None => Ok(()),
            },
        )?;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dual_read_address_is_realigned() {
        // rsemu sends the 28-bit phase `A << 4` as four bytes from bit 31.
        let a = 0x00_a1_80u32;
        let sent = (a << 4).to_be_bytes();
        assert_eq!(FlashReadFix::realign(sent), [0x00, 0xa1, 0x80, 0xff]);
        assert_eq!(
            FlashReadFix::realign((0x3f_f0_10u32 << 4).to_be_bytes()),
            [0x3f, 0xf0, 0x10, 0xff]
        );
    }

    #[test]
    fn fillers_fill_whole_fifo_loads() {
        for len in 1..600 {
            let mut b = alloc::vec![0xa0; len];
            fill(&mut b);
            assert_eq!(b.len() % FIFO, 0, "{len}");
            let mut at = len;
            while at < b.len() {
                let (item, n) = Cbor::decode(&b[at..]).unwrap().unwrap();
                assert!(item.get("method").is_some());
                at += n;
            }
        }
        for len in 26..=282 {
            assert_eq!(filler(len).len(), len);
        }
    }
}
