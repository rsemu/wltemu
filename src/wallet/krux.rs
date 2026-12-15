//! Krux on Kendryte K210 boards (docs/wallets/krux.md).
//!
//! Krux (`selfcustody/krux`, MIT/Apache-2.0) is MicroPython on the K210: a
//! MaixPy build with the wallet frozen in. A board here is a K210 machine:
//! rsemu's own where it has one (`m5stickv`, `maix-amigo`), else a wltemu
//! `.machine` in `machines/` that extends rsemu's `k210-soc` base (both RV64
//! harts, the boot ROM, SPI3's 16 MiB NOR) with the board's panel, PMU,
//! camera, touch panel and buttons, from the board's configuration in the
//! release ([`BoardSpec`]). One glue for every board: what differs is the
//! table below.
//!
//! **The real boot chain.** The release's `kboot.kfpkg` for the board is
//! programmed into the NOR as `ktool` would program it
//! ([`crate::firmware::krux::flash`]): Kboot at address 0, its
//! configuration, MaixPy at `0x80000`. rsemu's boot ROM checks and loads
//! Kboot from the NOR, and Kboot reads its configuration and starts MaixPy,
//! as on the device.
//!
//! Boards: the M5StickV (`krux-m5stickv`), the Sipeed Maix Amigo
//! (`krux-amigo`), Maix Dock (`krux-dock`, a rotary encoder), Maix Cube
//! (`krux-cube`), the Yahboom K210 module (`krux-yahboom`), Hiwonder's
//! WonderMV (`krux-wonder-mv`) and Wonder K (`krux-wonder-k`), the TZT
//! CanMV board (`krux-tzt`) and Embed Fire's (`krux-embed-fire`).

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::entropy::EntropyMeter;
use rsemu_core::host::chardev::{CharPort, ports};
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_cpu_riscv::Hart;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_periph::axp192::{Pmic, pek};
use rsemu_dev_periph::camera::scene::{self, Scene};
use rsemu_dev_periph::ft6x06::{Panel, touch};
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};

use super::{CameraImage, EntropyCount, Frame, InputEvent, Wallet};
use crate::catalog::{Input, Model};
use crate::firmware::Image;
use crate::firmware::krux::{self as fw, KruxImage};
use crate::{Error, Result};

/// The NOR on SPI3.
const FLASH_SIZE: usize = 16 << 20;
/// The scene the board's camera looks at (rsemu's `camera.sensor` default).
const CAMERA: &str = "camera";
/// The AXP192's power key (rsemu's `xpowers.axp192` default port).
const PEK: &str = "pek";
/// Console output kept for [`Wallet::diag`], at most.
const CONSOLE_KEEP: usize = 4096;

/// One K210 board.
struct BoardSpec {
    /// The release zip's directory suffix (`maixpy_<dir>`), and the catalog
    /// model's `internal` name.
    dir: &'static str,
    /// The machine the board is: rsemu's (`source` `None`), or the one a
    /// wltemu `.machine` file declares.
    machine: &'static str,
    /// A wltemu `.machine` (`machines/krux-*.machine`) for a board rsemu has
    /// no machine for: it `include`s rsemu's `k210-soc` and extends it.
    source: Option<&'static str>,
    /// The catalog's button labels and the names rsemu's keypad gives them.
    keys: &'static [(&'static str, &'static str)],
    /// The touch panel's controller, on a board that has one.
    touch: Option<TouchKind>,
    /// A rotary encoder's two detent directions, on a board that has one.
    encoder: Option<&'static Encoder>,
    /// The board's AXP192/AXP173 power key is a host input (`power`).
    pek: bool,
}

/// Which touch controller class a board's machine has, and so which host
/// port type it is driven through.
#[derive(Debug, Clone, Copy)]
enum TouchKind {
    /// `focaltech.ft6x06` (the FT6x36 boards, and Embed Fire's CST816S
    /// stand-in, which is register-compatible for what Krux reads).
    Ft6x06,
    /// `goodix.gt911`.
    Gt911,
}

/// A quadrature rotary encoder whose two contacts are keys of the board's
/// `keypad.matrix` (rsemu has no encoder part: a declared stop-gap).
///
/// A detent is one whole quadrature cycle: the four contact changes, each
/// [`Encoder::STEP_NS`] after the last, which Krux's `rotary.py` counts as
/// one step (it counts the first change of a cycle and ignores the rest
/// inside its 80 ms debounce).
#[derive(Debug)]
struct Encoder {
    /// The label that turns it one detent towards Krux's "next" (its
    /// `_right`, `encoder.value += 1`).
    next: &'static str,
    /// The label that turns it one detent towards "previous".
    prev: &'static str,
    /// The keypad names of the contacts on `ENCODER[0]` and `ENCODER[1]`.
    pins: [&'static str; 2],
}

impl Encoder {
    /// Between two contact changes of a detent: 20 ms, a detent in 60 ms,
    /// an unhurried turn of a KY-040 by hand [?]. Krux's handler reads both
    /// contacts when MicroPython gets round to it (its input loop sleeps
    /// 10 ms between polls), so changes much closer than that are read
    /// together and the detent can be lost; the whole detent still falls
    /// inside the 80 ms debounce, so it counts once.
    const STEP_NS: u64 = 20_000_000;

    /// The four changes of one detent, as (contact index, closed). Krux
    /// reads `(ENCODER[0], ENCODER[1])`, high when open; "next" walks
    /// (1,1) -> (1,0) -> (0,0) -> (0,1) -> (1,1), its `_right` table, and
    /// "previous" the other way round.
    const NEXT: [(usize, bool); 4] = [(1, true), (0, true), (1, false), (0, false)];
    const PREV: [(usize, bool); 4] = [(0, true), (1, true), (0, false), (1, false)];
}

/// rsemu's `m5stickv`: M5Stack's schematic (`k210_CAMv2.pdf`) for every pad,
/// the OV7740 on I2C2 answering 0x7742, the AXP192's PEK on the host port
/// `pek`. Buttons A (front, IO36) and B (side, IO37).
const M5STICKV: BoardSpec = BoardSpec {
    dir: "m5stickv",
    machine: "m5stickv",
    source: None,
    keys: &[("a", "A"), ("b", "B")],
    touch: None,
    encoder: None,
    pek: true,
};

/// rsemu's `maix-amigo`: the ILI9486 (320 x 480, portrait as Krux draws it)
/// on SPI0's 8-bit MCU bus, the AXP173 and the FT6x36 on I2C0, the OV7740,
/// buttons A (enter, IO16), B (next, IO20) and C (back, IO23). Krux's
/// `maixpy_amigo` board files for the pads; Sipeed's schematic was not to
/// hand (rsemu's machine file marks what is the firmware's word).
const AMIGO: BoardSpec = BoardSpec {
    dir: "amigo",
    machine: "maix-amigo",
    source: None,
    keys: &[("a", "A"), ("b", "B"), ("c", "C")],
    touch: Some(TouchKind::Ft6x06),
    encoder: None,
    pek: true,
};

/// `machines/krux-dock.machine`: the ST7789 on SPI0, the GC0328, the
/// encoder's push switch (IO9) and its contacts (IO10, IO11).
const DOCK: BoardSpec = BoardSpec {
    dir: "dock",
    machine: "krux-dock",
    source: Some(include_str!("../../machines/krux-dock.machine")),
    keys: &[("a", "A")],
    touch: None,
    encoder: Some(&Encoder {
        next: "cw",
        prev: "ccw",
        pins: ["ENC1", "ENC2"],
    }),
    pek: false,
};

/// `machines/krux-cube.machine`: the 240 x 240 ST7789, the AXP173, the
/// OV7740, the three-way button (A IO10, B IO16, C IO11).
const CUBE: BoardSpec = BoardSpec {
    dir: "cube",
    machine: "krux-cube",
    source: Some(include_str!("../../machines/krux-cube.machine")),
    keys: &[("a", "A"), ("b", "B"), ("c", "C")],
    touch: None,
    encoder: None,
    pek: false,
};

/// `machines/krux-yahboom.machine`: the ST7789, the FT6x36, the GC2145,
/// buttons B (IO16) and C (IO17).
const YAHBOOM: BoardSpec = BoardSpec {
    dir: "yahboom",
    machine: "krux-yahboom",
    source: Some(include_str!("../../machines/krux-yahboom.machine")),
    keys: &[("b", "B"), ("c", "C")],
    touch: Some(TouchKind::Ft6x06),
    encoder: None,
    pek: false,
};

/// `machines/krux-wonder-mv.machine`: the ST7789, the FT6x36, the GC2145,
/// buttons A (IO26) and B (IO47).
const WONDER_MV: BoardSpec = BoardSpec {
    dir: "wonder_mv",
    machine: "krux-wonder-mv",
    source: Some(include_str!("../../machines/krux-wonder-mv.machine")),
    keys: &[("a", "A"), ("b", "B")],
    touch: Some(TouchKind::Ft6x06),
    encoder: None,
    pek: false,
};

/// `machines/krux-wonder-k.machine`: the ST7789, the GT911, the GC2145,
/// buttons A (IO25) and B (IO31).
const WONDER_K: BoardSpec = BoardSpec {
    dir: "wonder_k",
    machine: "krux-wonder-k",
    source: Some(include_str!("../../machines/krux-wonder-k.machine")),
    keys: &[("a", "A"), ("b", "B")],
    touch: Some(TouchKind::Gt911),
    encoder: None,
    pek: false,
};

/// `machines/krux-tzt.machine`: the ST7789, the FT6x36, the GC2145,
/// buttons A (IO16), B (IO12), C (IO11) and X (IO13).
const TZT: BoardSpec = BoardSpec {
    dir: "tzt",
    machine: "krux-tzt",
    source: Some(include_str!("../../machines/krux-tzt.machine")),
    keys: &[("a", "A"), ("b", "B"), ("c", "C"), ("x", "X")],
    touch: Some(TouchKind::Ft6x06),
    encoder: None,
    pek: false,
};

/// `machines/krux-embed-fire.machine`: the ST7789V, the CST816S (its
/// stand-in), the GC2145 (units also ship with an OV2640), button B (IO16).
const EMBED_FIRE: BoardSpec = BoardSpec {
    dir: "embed_fire",
    machine: "krux-embed-fire",
    source: Some(include_str!("../../machines/krux-embed-fire.machine")),
    keys: &[("b", "B")],
    touch: Some(TouchKind::Ft6x06),
    encoder: None,
    pek: false,
};

/// Every board, by its catalog model's `internal` name (its `dir`).
const BOARDS: &[&BoardSpec] = &[
    &M5STICKV,
    &AMIGO,
    &DOCK,
    &CUBE,
    &YAHBOOM,
    &WONDER_MV,
    &WONDER_K,
    &TZT,
    &EMBED_FIRE,
];

fn spec(model: &Model) -> Result<&'static BoardSpec> {
    BOARDS
        .iter()
        .copied()
        .find(|b| b.dir == model.internal)
        .ok_or(Error::Unimplemented("this Krux board"))
}

/// A board's touch panel, through its controller's host port.
enum TouchPanel {
    Ft6x06(Arc<Panel>),
    Gt911(Arc<rsemu_dev_periph::gt911::Panel>),
}

impl TouchPanel {
    fn set(&self, down: bool, x: u16, y: u16) {
        match self {
            TouchPanel::Ft6x06(p) => p.set(0, down, x, y),
            TouchPanel::Gt911(p) => p.set(0, down, x, y),
        }
    }
}

pub(crate) fn open(model: &'static Model, image: Image, bytes: &[u8]) -> Result<Box<dyn Wallet>> {
    let Image::Krux(img) = image else {
        return Err(Error::WrongModel);
    };
    Ok(Box::new(Krux::build(model, &img, bytes)?))
}

/// [`crate::wallet::open`] for a Krux board, keeping the concrete type (for
/// [`Krux::console`]).
pub fn open_board(id: &str, bytes: &[u8]) -> Result<Krux> {
    let model = crate::catalog::model(id).ok_or(Error::UnknownModel)?;
    let Image::Krux(img) = crate::firmware::identify(bytes)? else {
        return Err(Error::WrongModel);
    };
    Krux::build(model, &img, bytes)
}

/// The save state's board section (`Wallet::save_board`).
const STATE_TAG: &str = "krux/1";

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

/// A running Krux board.
pub struct Krux {
    model: &'static Model,
    board: &'static BoardSpec,
    machine: Machine,
    harts: Vec<Arc<Hart>>,
    panel: PanelScanout,
    surface: Surface,
    seen: u64,
    generation: u64,
    keys: Arc<Keys>,
    pek: Option<Arc<Pmic>>,
    touch: Option<TouchPanel>,
    /// An encoder's contact changes still to make: (virtual time in ns,
    /// contact index, closed), in time order.
    pending: VecDeque<(u64, usize, bool)>,
    scene: Arc<Scene>,
    console: Arc<CharPort>,
    log: Vec<u8>,
    meters: Vec<Option<Arc<EntropyMeter>>>,
}

impl core::fmt::Debug for Krux {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Krux")
            .field("model", &self.model.id)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Krux {
    fn build(model: &'static Model, img: &KruxImage, bytes: &[u8]) -> Result<Krux> {
        let board = spec(model)?;
        let pkg = fw::kfpkg(img, bytes, board.dir)?;
        let flash = fw::flash(&pkg, FLASH_SIZE)?;

        let cat = crate::emu::catalog().map_err(rs)?;
        let source = match board.source {
            Some(text) => text,
            None => {
                cat.machine(board.machine)
                    .ok_or(Error::Unimplemented(
                        "rsemu was built without the K210 boards",
                    ))?
                    .source
            }
        };

        let cores: Arc<Captured<Hart>> = Arc::new(Captured::new());
        let kept = Arc::clone(&cores);
        let registry = cat.registry().clone();
        let mut bindings = cat.bindings().clone();
        bindings.replace("cpu.riscv", move |props| {
            let hart = Arc::new(Hart::from_props(props)?);
            kept.push(&hart);
            Ok(hart)
        });
        let mut options = BuildOptions::new()
            .with_classes(cat.classes().clone())
            .with_bindings(bindings)
            .with_includes(cat.includes());
        // The description includes the `k210-soc` base it extends (rsemu's
        // boards and wltemu's alike), so the text declares two machines:
        // build the board.
        options.resolve.machine = Some(String::from(board.machine));
        // The whole NOR as the flasher leaves it: the boot ROM model checks
        // and loads Kboot from address 0, and Kboot starts MaixPy.
        options.realize.media.insert("flash", flash);
        // The ROM's `firmware` slot (an application loaded directly) bound
        // empty: "empty, the flash is read" (rsemu's `k210.boot`). Left unbound
        // the build fails (rsemu#191).
        options.realize.media.insert("firmware", Vec::new());
        capture::install(&mut options).map_err(rs)?;
        let keys = keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?;
        let pek = match board.pek {
            true => Some(pek::open(&options.realize.hosts, PEK).map_err(rs)?),
            false => None,
        };
        let scene = scene::open(&options.realize.hosts, CAMERA).map_err(rs)?;
        let hosts = &options.realize.hosts;
        let touch = match board.touch {
            Some(TouchKind::Ft6x06) => Some(TouchPanel::Ft6x06(
                touch::open(hosts, rsemu_dev_periph::ft6x06::DEFAULT_TOUCH_PORT).map_err(rs)?,
            )),
            Some(TouchKind::Gt911) => Some(TouchPanel::Gt911(
                rsemu_dev_periph::gt911::touch::open(
                    hosts,
                    rsemu_dev_periph::gt911::DEFAULT_TOUCH_PORT,
                )
                .map_err(rs)?,
            )),
            None => None,
        };
        let console = ports::open(&options.realize.hosts, "console").map_err(rs)?;

        let machine =
            rsemu_core::machine::build(model.id, source, &registry, &options).map_err(rs)?;
        let harts = cores.all();
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        // The K210 has no TRNG block the firmware reads; MaixPy's `os.urandom`
        // is a software generator [?]. Nothing to meter yet.
        let meters = model.entropy_sources().map(|_| None).collect();
        let mut k = Krux {
            model,
            board,
            machine,
            harts,
            panel,
            surface,
            seen: u64::MAX,
            generation: 0,
            keys,
            pek,
            touch,
            pending: VecDeque::new(),
            scene,
            console,
            log: Vec::new(),
            meters,
        };
        k.refresh();
        Ok(k)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            self.generation += 1;
        }
        let out = self.console.drain();
        if !out.is_empty() {
            self.log.extend_from_slice(&out);
            if self.log.len() > CONSOLE_KEEP {
                let cut = self.log.len() - CONSOLE_KEEP;
                self.log.drain(..cut);
            }
        }
    }

    /// Run to `end` (virtual ns), making each pending encoder contact change
    /// at its time on the way.
    fn run_to(&mut self, end: u64) -> Result<()> {
        while let Some(&(at, pin, closed)) = self.pending.front() {
            if at > end {
                break;
            }
            let now = self.machine.now().as_nanos();
            if at > now {
                self.machine
                    .run_for(GlobalTime::from_nanos(at - now))
                    .map_err(rs)?;
            }
            self.pending.pop_front();
            if let Some(enc) = self.board.encoder {
                self.keys.press(enc.pins[pin], closed);
            }
        }
        let now = self.machine.now().as_nanos();
        if end > now {
            self.machine
                .run_for(GlobalTime::from_nanos(end - now))
                .map_err(rs)?;
        }
        Ok(())
    }

    /// Turn the encoder one detent: its four contact changes from now on,
    /// after any still to come. The first is made at once.
    fn detent(&mut self, steps: &[(usize, bool); 4]) {
        let now = self.machine.now().as_nanos();
        let mut at = self
            .pending
            .back()
            .map_or(now, |&(t, _, _)| t + Encoder::STEP_NS);
        for &(pin, closed) in steps {
            self.pending.push_back((at, pin, closed));
            at += Encoder::STEP_NS;
        }
        while let Some(&(at, pin, closed)) = self.pending.front() {
            if at > now {
                break;
            }
            self.pending.pop_front();
            if let Some(enc) = self.board.encoder {
                self.keys.press(enc.pins[pin], closed);
            }
        }
    }

    /// A debugger's read of a 32-bit word of the K210's address space (no
    /// side effects on a peripheral that models them). `None` where nothing
    /// answers.
    pub fn peek32(&self, addr: u64) -> Option<u32> {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem")?;
        mem.read(addr, Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }

    /// Everything the firmware printed on its console (UARTHS) lately, the
    /// last few KiB of it.
    pub fn console(&self) -> &[u8] {
        &self.log
    }
}

impl Wallet for Krux {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        let end = self.machine.now().as_nanos().saturating_add(ns);
        let r = self.run_to(end);
        self.refresh();
        r
    }

    fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.surface.width() as u16,
            height: self.surface.height() as u16,
            rgba: self.surface.pixels(),
            generation: self.generation,
        }
    }

    fn input(&mut self, ev: InputEvent) {
        let (index, down) = match ev {
            InputEvent::Button { index, down } => (index, down),
            // In the display's frame; the panel's own axes are the machine
            // file's (on the Amigo, X from the glass's left edge, as the
            // picture runs: rsemu 0.0.30).
            InputEvent::Touch { x, y, down } => {
                if let Some(p) = &self.touch {
                    p.set(down, x, y);
                }
                return;
            }
            InputEvent::Key { .. } => return,
        };
        let labels = match self.model.input.first() {
            Some(Input::Buttons(l)) => *l,
            _ => return,
        };
        match labels.get(usize::from(index)).copied() {
            // The AXP192's power key.
            Some("power") => {
                if let Some(pek) = &self.pek {
                    pek.set_key(down);
                }
            }
            // A detent of the encoder, on the press; the release does
            // nothing (a detent is not held).
            Some(name) if self.board.encoder.is_some_and(|e| e.next == name) => {
                if down {
                    self.detent(&Encoder::NEXT);
                }
            }
            Some(name) if self.board.encoder.is_some_and(|e| e.prev == name) => {
                if down {
                    self.detent(&Encoder::PREV);
                }
            }
            Some(name) => {
                if let Some((_, key)) = self.board.keys.iter().find(|(l, _)| *l == name) {
                    self.keys.press(key, down);
                }
            }
            None => {}
        }
    }

    fn camera(&mut self, image: Option<CameraImage>) -> Result<()> {
        self.scene.show(image.map(CameraImage::into_rsemu));
        Ok(())
    }

    fn diag(&self) -> String {
        let mut s = String::new();
        for (i, h) in self.harts.iter().enumerate() {
            let c = h.csrs();
            s += &alloc::format!(
                "hart{i} pc={:#x} ra={:#x} mcause={:#x} mepc={:#x} mtval={:#x} ",
                h.pc(),
                h.x(1),
                c.mcause,
                c.mepc,
                c.mtval
            );
        }
        // The touch controller's report state and its interrupt line.
        match &self.touch {
            Some(TouchPanel::Ft6x06(p)) => {
                s += &alloc::format!(
                    "touch td={:#x} int={} ",
                    p.register(0x02),
                    if p.interrupting() { "low" } else { "high" }
                );
            }
            Some(TouchPanel::Gt911(p)) => {
                s += &alloc::format!(
                    "touch status={:#x} int={:?} ",
                    p.register(0x814e),
                    p.int_level()
                );
            }
            None => {}
        }
        let tail = self.log.rsplit(|&b| b == b'\n').find(|l| !l.is_empty());
        if let Some(line) = tail {
            s += &alloc::format!("console: {:?}", String::from_utf8_lossy(line));
        }
        s
    }

    fn entropy(&self) -> Vec<EntropyCount> {
        self.meters
            .iter()
            .map(|m| {
                m.as_ref()
                    .map_or_else(EntropyCount::default, |m| EntropyCount {
                        draws: m.draws(),
                        delivered: m.delivered(),
                        internal: m.internal(),
                    })
            })
            .collect()
    }

    fn usb_take(&mut self) -> Box<[u8]> {
        Box::from([])
    }

    fn usb_send(&mut self, _data: &[u8]) {}

    /// The machine: every device (the core, RAM, the flash with what the
    /// firmware wrote, the panel, the camera, the keys); on a board with an
    /// encoder, the contact changes of a detent still under way. The console
    /// log is what the front end has seen, not state.
    fn save_board(&self) -> Result<Vec<u8>> {
        let encoder = self.board.encoder.is_some();
        crate::wallet::state::board_section(STATE_TAG, &self.machine, |w| {
            if encoder {
                w.u32(self.pending.len() as u32);
                for &(at, pin, closed) in &self.pending {
                    w.u64(at);
                    w.u8(pin as u8);
                    w.bool(closed);
                }
            }
            Ok(())
        })
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        let encoder = self.board.encoder.is_some();
        let mut pending = VecDeque::new();
        crate::wallet::state::load_board_section(STATE_TAG, bytes, &mut self.machine, |r| {
            if encoder {
                for _ in 0..r.u32()? {
                    let at = r.u64()?;
                    let pin = usize::from(r.u8()? & 1);
                    pending.push_back((at, pin, r.bool()?));
                }
            }
            Ok(())
        })?;
        self.pending = pending;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }
}
