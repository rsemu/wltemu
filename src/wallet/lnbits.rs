//! The LNbits hardware wallet, "Bowser" (docs/wallets/lnbits.md).
//!
//! Bowser (`lnbits/hardware-wallet`, MIT) is an Arduino-ESP32 sketch built
//! per board target; each target is an off-the-shelf ESP32 board with no
//! secure element. The board here is rsemu's `esp32` machine (described
//! wired as the Jade v1.1) rewired as the target's board
//! (`machines/lnbits-*.board` says what changes and why).
//!
//! **Boot.** A release is a zip for ESP Web Tools ([`crate::firmware::lnbits`]):
//! the Arduino core's second-stage bootloader at 0x1000, the partition table
//! at 0x8000, the OTA data at 0xE000 and the app at 0x10000, written over an
//! erased flash. rsemu's boot stand-in finds the bootloader at 0x1000 and
//! runs it, as the ROM does, and the bootloader boots the app.
//!
//! **The host link.** The board's USB socket reaches UART0 through a USB-UART
//! bridge, and Bowser reads newline-ended text commands there at 9600 baud
//! (`wallet/800_setup.ino`, `701_events.ino`). The bridge is not modelled
//! (a byte pipe in its place): [`Wallet::usb_send`] and [`Wallet::usb_take`]
//! are UART0's bytes. `drive::lnbits` speaks the protocol.
//!
//! **Stop-gaps** for what rsemu does not do yet, each named where it is
//! made: the address of a dual-I/O flash read ([`dioaddr`], rsemu#287),
//! whole FIFO loads on UART0 ([`fill`], rsemu#282), the panel's BGR colour
//! filter ([`bgr`], rsemu#299), the pad pull-ups of the keyboard module's
//! rows (rsemu#300, the board file), and the padding segment at address 0
//! (rsemu#279, the board file).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::host::chardev::{CharPort, ports};
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_cpu_xtensa::Cpu;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_esp32::boot::Boot;
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};

use super::{EntropyCount, Frame, InputEvent, Wallet};
use crate::board::Edit;
use crate::catalog::{Input, Model};
use crate::firmware::Image;
use crate::firmware::lnbits::LnbitsImage;
use crate::{Error, Result};

mod dioaddr;

/// One board target.
struct BoardSpec {
    /// Bowser's target name (`lilygo_tdisplay`), as its release names it.
    target: &'static str,
    /// rsemu's machine for the SoC.
    machine: &'static str,
    /// The flash size, bytes.
    flash: usize,
    /// The catalog's button labels and the names the board's keypad gives
    /// them.
    keys: &'static [(&'static str, &'static str)],
    /// The board fragment, spliced in before the machine's closing brace.
    fragment: &'static str,
    /// Changes to the machine's own statements.
    edits: &'static [Edit],
}

/// The LILYGO T-Display: rsemu's `esp32` without the Jade's PSRAM, camera
/// and PMIC, its panel on VSPI with D/C on GPIO 16, two buttons on GPIO 0
/// and 35 (machines/lnbits-tdisplay.board).
const TDISPLAY: BoardSpec = BoardSpec {
    target: "lilygo_tdisplay",
    machine: "esp32",
    flash: 4 << 20,
    keys: &[("accept", "accept"), ("cancel", "cancel")],
    fragment: include_str!("../../machines/lnbits-tdisplay.board"),
    edits: &[
        Edit {
            find: "  object psram \"psram.qspi\"   { size = psram-size, bus = \"flash\", cs = 1, eid = 0x200000000000 }\n",
            replace: "",
            why: "the T-Display has no PSRAM",
        },
        Edit {
            find: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash\", cs = 0, image = \"flash\" }\n",
            replace: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash-part\", cs = 0, image = \"flash\" }\n",
            why: "the flash behind the rsemu#287 stop-gap (dioaddr.rs)",
        },
        Edit {
            find: "    bus = \"spi2\", cs = 0\n",
            replace: "    bus = \"spi3\", cs = 0\n",
            why: "the T-Display's panel is on VSPI (SPI3)",
        },
        Edit {
            find: "  wire gpio.out13 -> tft.dc\n",
            replace: "  wire gpio.out16 -> tft.dc\n",
            why: "the T-Display's panel D/C is GPIO 16",
        },
        Edit {
            find: "  object camsensor \"camera.sensor\" { model = camera, bus = \"i2c1\", port = \"dvp0\" }\n",
            replace: "",
            why: "the T-Display has no camera",
        },
        Edit {
            find: "  wire i2s0.vsync -> gpio.in22\n",
            replace: "",
            why: "the T-Display has no camera (GPIO 22 is a keypad row)",
        },
        Edit {
            find: "  object pmu \"xpowers.axp192\" { bus = \"i2c0\", clock = slowclk, acin-mv = 5000, acin-ma = 100 }\n",
            replace: "",
            why: "the T-Display has no AXP192",
        },
        Edit {
            find: "    rows = 1, cols = 4\n    layout = \"left,right,press,key1\"\n",
            replace: "    rows = 1, cols = 2\n    layout = \"accept,cancel\"\n",
            why: "the T-Display's two buttons",
        },
        Edit {
            find: "  wire buttons.col0 -> gpio.in37 { pull = \"up\" }   # wheel: back\n  wire buttons.col1 -> gpio.in39 { pull = \"up\" }   # wheel: forward\n  wire buttons.col2 -> gpio.in38 { pull = \"up\" }   # wheel push\n  wire buttons.col3 -> gpio.in33 { pull = \"up\" }   # front button\n",
            replace: "  wire buttons.col0 -> gpio.in0 { pull = \"up\" }    # S1: IO0, accept\n  wire buttons.col1 -> gpio.in35 { pull = \"up\" }   # KEY1: IO35, cancel\n",
            why: "the T-Display's buttons are on GPIO 0 and 35",
        },
    ],
};

fn spec(model: &Model) -> Result<&'static BoardSpec> {
    match model.internal {
        "lilygo_tdisplay" => Ok(&TDISPLAY),
        _ => Err(Error::Unimplemented(
            "this Bowser board (rsemu lacks its panel or touch controller; docs/wallets/lnbits.md)",
        )),
    }
}

pub(crate) fn open(
    model: &'static Model,
    image: Image,
    seed: Option<u64>,
) -> Result<Box<dyn Wallet>> {
    let Image::Lnbits(img) = image else {
        return Err(Error::WrongModel);
    };
    Ok(Box::new(Bowser::build(model, &img, seed)?))
}

/// [`crate::wallet::open`] for a Bowser board, keeping the concrete type.
pub fn open_board(id: &str, bytes: &[u8]) -> Result<Bowser> {
    let model = crate::catalog::model(id).ok_or(Error::UnknownModel)?;
    let Image::Lnbits(img) = crate::firmware::identify(bytes)? else {
        return Err(Error::WrongModel);
    };
    Bowser::build(model, &img, None)
}

/// `glass` (W x H, RGBA) turned a quarter to the left into `out` (H x W):
/// the glass's right column becomes the top row. TFT_eSPI's rotation 1 on
/// the ST7789 is `MADCTL` MX | MV (`ST7789_Rotation.h`): landscape, the
/// glass's portrait frame turned.
fn rotate_left(glass: &Surface, out: &mut Vec<u8>) {
    let (w, h) = (glass.width() as usize, glass.height() as usize);
    let src = glass.pixels();
    out.resize(w * h * 4, 0);
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = (y, w - 1 - x);
            let d = (ny * h + nx) * 4;
            let s = (y * w + x) * 4;
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
}

/// **Stop-gap** for the panel's colour filter: the T-Display's ST7789V
/// module is wired BGR, which TFT_eSPI answers by setting `MADCTL`'s BGR bit
/// for it (`ST7789_Defines.h`: `TFT_MAD_BGR` wherever `CGRAM_OFFSET` is set,
/// as it is for the 135 x 240 module), so red is red on the glass. rsemu's
/// `sitronix.st77xx` has no property for the filter order and applies the
/// bit to an RGB glass: red and blue are swapped back here (rsemu#299).
fn bgr(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
}

/// The UART FIFO's depth (ESP32 TRM v5.9 §13.3.3: 128 bytes).
const FIFO: usize = 128;

/// Stop-gap for rsemu#282: rsemu's UART does not keep `MEM_RX_STATUS`, so
/// ESP-IDF's driver (under the Arduino core's `HardwareSerial`) reads a
/// whole 128-byte FIFO load whenever any byte is in it, and the zeros past
/// what was sent would become part of the next command. A burst is filled
/// to whole FIFO loads with newlines: Bowser trims each line and skips an
/// empty one (`awaitSerialEvent`, `wallet/701_events.ino`), so they are
/// no-ops there, as the Jade's `ping` fillers are.
fn fill(burst: &mut Vec<u8>) {
    let n = burst.len().next_multiple_of(FIFO);
    burst.resize(n, b'\n');
}

/// How long one FIFO load takes on the line: the USB-UART bridge sends at
/// the rate the host opened the port at, 9600 baud for Bowser
/// (`Serial.begin(9600)`, `wallet/800_setup.ino`; the companion web app
/// opens it so), ten bits a byte (8N1). rsemu's UART takes bytes from its
/// port at its pump rate, far faster; fed at once, a long command left 0.8.0
/// deaf to every later one (the Arduino core's 256-byte receive buffer
/// overrunning, likely), which a 9600-baud line does not do. The board
/// hands the bytes over a FIFO load at a time, each when the line would
/// have delivered it.
const LOAD_NS: u64 = FIFO as u64 * 10 * 1_000_000_000 / 9600;

/// The save state's board section (`Wallet::save_board`).
const STATE_TAG: &str = "lnbits/1";

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

/// A running Bowser board.
pub struct Bowser {
    model: &'static Model,
    board: &'static BoardSpec,
    machine: Machine,
    cores: Vec<Arc<Cpu>>,
    boot: Arc<Boot>,
    panel: PanelScanout,
    surface: Surface,
    /// The picture as the user sees it (landscape), RGBA.
    screen: Vec<u8>,
    seen: u64,
    generation: u64,
    keys: Arc<Keys>,
    link: Arc<CharPort>,
    /// What came from the device and the host has not taken.
    rx: Vec<u8>,
    /// What the host sent that is still on its way down the line, and
    /// when (virtual ns) the next FIFO load of it may arrive ([`LOAD_NS`]).
    tx: alloc::collections::VecDeque<u8>,
    next_load: u64,
    /// The release's `ESP_IMAGE_SHA256.txt`.
    app_sha256: Option<String>,
}

impl core::fmt::Debug for Bowser {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Bowser")
            .field("model", &self.model.id)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Bowser {
    fn build(model: &'static Model, img: &LnbitsImage, seed: Option<u64>) -> Result<Bowser> {
        let board = spec(model)?;
        if img.target != board.target {
            return Err(Error::WrongModel);
        }
        let flash = img.flash(board.flash)?;

        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(board.machine).ok_or(Error::Unimplemented(
            "rsemu was built without the ESP32 machine",
        ))?;
        let source =
            crate::board::compose_with(entry.source, board.edits, model.id, board.fragment)?;

        let captured: Arc<Captured<Cpu>> = Arc::new(Captured::new());
        let kept = Arc::clone(&captured);
        let mut registry = cat.registry().clone();
        let mut classes = cat.classes().clone();
        let mut bindings = cat.bindings().clone();
        dioaddr::install(&mut registry, &mut classes, &mut bindings).map_err(rs)?;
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
            .with_classes(classes)
            .with_bindings(bindings)
            .with_includes(cat.includes());
        options.realize.media.insert("flash", flash);
        // The machine seed: the eFuses' MAC and the RNG's stream derive
        // from it (rsemu's `seed` parameter).
        if let Some(s) = seed {
            options
                .resolve
                .params
                .push((String::from("seed"), alloc::format!("{s}")));
        }
        capture::install(&mut options).map_err(rs)?;
        let keys = keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?;
        let link = ports::open(&options.realize.hosts, "console").map_err(rs)?;

        let machine =
            rsemu_core::machine::build(model.id, &source, &registry, &options).map_err(rs)?;
        let cores = captured.all();
        let boot = boot_slot
            .all()
            .pop()
            .ok_or(Error::Unimplemented("the machine has no boot stand-in"))?;
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let mut b = Bowser {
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
            link,
            rx: Vec::new(),
            tx: Default::default(),
            next_load: 0,
            app_sha256: img.app_sha256.clone(),
        };
        b.refresh();
        Ok(b)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            rotate_left(&self.surface, &mut self.screen);
            bgr(&mut self.screen);
            self.generation += 1;
        }
        self.link.drain_into(&mut self.rx);
    }

    /// Core `n` (0 the PRO CPU, 1 the APP CPU), for a debugger.
    pub fn core(&self, n: usize) -> Option<&Arc<Cpu>> {
        self.cores.get(n)
    }

    /// The SHA-256 the release says its app image carries
    /// (`ESP_IMAGE_SHA256.txt`): what the device shows at its first boot.
    pub fn app_sha256(&self) -> Option<&str> {
        self.app_sha256.as_deref()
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

impl Wallet for Bowser {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        let end = self.machine.now().as_nanos() + ns;
        // The host's bytes arrive a FIFO load at a time, at the line rate.
        loop {
            let now = self.machine.now().as_nanos();
            if !self.tx.is_empty() && self.next_load <= now {
                let n = self.tx.len().min(FIFO);
                let load: Vec<u8> = self.tx.drain(..n).collect();
                self.link.feed(&load);
                self.next_load = now + LOAD_NS;
            }
            let until = if self.tx.is_empty() {
                end
            } else {
                self.next_load.min(end)
            };
            if until > now {
                self.machine
                    .run_for(GlobalTime::from_nanos(until - now))
                    .map_err(rs)?;
            }
            if until >= end {
                break;
            }
        }
        self.refresh();
        Ok(())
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
        if let Some((_, key)) = self.board.keys.iter().find(|(l, _)| l == name) {
            self.keys.press(key, down);
        }
    }

    fn diag(&self) -> String {
        let mut s = String::new();
        for (i, c) in self.cores.iter().enumerate() {
            // EXCCAUSE, EPC1, EXCVADDR (Xtensa ISA RM, Table 5-1 special
            // register numbers 232, 177, 238).
            let sr = |n| c.sr(n).unwrap_or(0);
            s += &alloc::format!(
                "cpu{i} pc={:#010x} a0={:#010x} sp={:#010x} exccause={} epc1={:#010x} excvaddr={:#010x} {}",
                c.pc(),
                c.a(0),
                c.a(1),
                sr(232),
                sr(177),
                sr(238),
                if c.is_waiting() { "waiti " } else { "" }
            );
        }
        let waiting = self.link.pending_input();
        if waiting > 0 {
            s += &alloc::format!("link: {waiting} bytes not read yet ");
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
        let mut burst = data.to_vec();
        fill(&mut burst);
        self.tx.extend(burst);
    }

    /// The machine: both cores, RAM, the flash with what the firmware
    /// wrote (SPIFFS, NVS), the panel, the keys.
    fn save_board(&self) -> Result<Vec<u8>> {
        crate::wallet::state::board_section(STATE_TAG, &self.machine, |_| Ok(()))
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        crate::wallet::state::load_board_section(STATE_TAG, bytes, &mut self.machine, |_| Ok(()))?;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_makes_whole_fifo_loads_of_newlines() {
        for len in 1..300 {
            let mut b = alloc::vec![b'x'; len];
            fill(&mut b);
            assert_eq!(b.len() % FIFO, 0);
            assert!(b[len..].iter().all(|&c| c == b'\n'));
        }
    }
}
