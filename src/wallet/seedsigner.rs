//! SeedSigner on a Raspberry Pi Zero (docs/wallets/seedsigner.md).
//!
//! SeedSigner (`SeedSigner/seedsigner`, MIT) is a Python application on
//! SeedSigner OS, a Buildroot Linux for the Pi. A release is a whole SD-card
//! image; the board here is rsemu's `seedsigner` machine (its `raspi0`, the
//! BCM2835 with its ARM1176JZF-S and 512 MiB, plus the Waveshare 1.3" LCD
//! HAT: the ST7789 on SPI0, the joystick and three keys on GPIO), with the
//! image in its SD socket. wltemu adds nothing to the wiring: the HAT is
//! rsemu's, from Waveshare's wiki.
//!
//! **The boot.** On the board the VideoCore's closed firmware
//! (`bootcode.bin`, `start_x.elf`) reads `config.txt` off the card and
//! starts the ARM in the kernel; rsemu's `bcm2835.boot` does what that
//! firmware is documented to do instead (config.txt, the kernel, the device
//! tree with its `dtparam`s and overlays, the command line), a named
//! stand-in. Everything from the kernel's first instruction on is the
//! release's own code: Linux, its initramfs, Python and SeedSigner.
//!
//! **The camera** is a second named stand-in: the OV5647 is the
//! VideoCore's, behind MMAL over VCHIQ, so rsemu's `bcm2835.vchiq` answers
//! for the VideoCore at that boundary and fills camera buffers from the
//! host scene `camera` ([`Wallet::camera`]).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::dev::medium;
use rsemu_core::entropy::EntropyMeter;
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_cpu_arm::aprofile::Arm;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_periph::camera::scene::{self, Scene};
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};

use super::{CameraImage, EntropyCount, Frame, InputEvent, KeyTiming, Wallet};
use crate::catalog::{Input, Model};
use crate::firmware::Image;
use crate::firmware::seedsigner::SdImage;
use crate::{Error, Result};

/// rsemu's board: raspi0 with the HAT.
const MACHINE: &str = "seedsigner";
/// The machine's SD drive (`sd.card`'s `drive`): the card the run puts in.
const DRIVE: &str = "sd";
/// The scene in front of the camera (`bcm2835.vchiq`'s default).
const CAMERA: &str = "camera";
/// The TRNGs: the SoC's RNG block.
const ENTROPY: &[&str] = &["rng"];
/// The save state's board section (`Wallet::save_board`).
const STATE_TAG: &str = "seedsigner/1";

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

pub(crate) fn open(model: &'static Model, image: Image, bytes: &[u8]) -> Result<Box<dyn Wallet>> {
    let Image::SeedSigner(card) = image else {
        return Err(Error::WrongModel);
    };
    Ok(Box::new(SeedSigner::build(model, &card, bytes)?))
}

/// The card's granularity: a whole MiB, which a standard-capacity CSD
/// expresses exactly up to 1 GiB (SD Physical Layer §5.3.2: the capacity is
/// `(C_SIZE + 1) * 2^(C_SIZE_MULT + 2) * 2^READ_BL_LEN`, at most 4096 units
/// of 256 KiB with 512-byte blocks).
const CARD_UNIT: usize = 1 << 20;

/// The card holding `image` from block 0, its capacity rounded up to
/// [`CARD_UNIT`].
fn card_medium(image: &[u8]) -> Arc<dyn medium::Medium> {
    let len = image.len().div_ceil(CARD_UNIT) * CARD_UNIT;
    if len == image.len() {
        return medium::from_bytes(image);
    }
    let mut card = Vec::with_capacity(len);
    card.extend_from_slice(image);
    card.resize(len, 0);
    medium::from_bytes(&card)
}

/// [`crate::wallet::open`] for SeedSigner, keeping the concrete type (for
/// [`SeedSigner::peek32`]).
pub fn open_board(id: &str, bytes: &[u8]) -> Result<SeedSigner> {
    let model = crate::catalog::model(id).ok_or(Error::UnknownModel)?;
    let Image::SeedSigner(card) = crate::firmware::identify(bytes)? else {
        return Err(Error::WrongModel);
    };
    SeedSigner::build(model, &card, bytes)
}

/// A running SeedSigner.
pub struct SeedSigner {
    model: &'static Model,
    machine: Machine,
    cpu: Arc<Arm>,
    panel: PanelScanout,
    surface: Surface,
    seen: u64,
    generation: u64,
    keys: Arc<Keys>,
    scene: Arc<Scene>,
    meters: Vec<Option<Arc<EntropyMeter>>>,
}

impl core::fmt::Debug for SeedSigner {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeedSigner")
            .field("model", &self.model.id)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl SeedSigner {
    fn build(model: &'static Model, _card: &SdImage, bytes: &[u8]) -> Result<SeedSigner> {
        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(MACHINE).ok_or(Error::Unimplemented(
            "rsemu was built without the SeedSigner board",
        ))?;

        let cores: Arc<Captured<Arm>> = Arc::new(Captured::new());
        let kept = Arc::clone(&cores);
        let registry = cat.registry().clone();
        let mut bindings = cat.bindings().clone();
        bindings.replace("cpu.arm", move |props| {
            let cpu = Arc::new(Arm::from_props(props)?);
            kept.push(&cpu);
            Ok(cpu)
        });
        let mut options = BuildOptions::new()
            .with_classes(cat.classes().clone())
            .with_bindings(bindings)
            .with_includes(cat.includes());
        // The description includes the `raspi0` it extends, so the text
        // declares two machines: build the board.
        options.resolve.machine = Some(String::from(MACHINE));
        // The machine's `kernel` slot (a bare-metal kernel that replaces the
        // card's) bound empty: the card's own kernel boots.
        options.realize.media.insert("kernel", Vec::new());
        // The release image on a card, as `dd` writes it: the image from
        // block 0, the card's capacity the image rounded up to whole MiB
        // (0.6.0's is 34 MiB and 512 bytes, which no standard-capacity CSD
        // expresses; a real card is larger still, and SeedSigner OS reads
        // nothing past its partition), the rest erased.
        medium::install(&options.realize.hosts, DRIVE, card_medium(bytes)).map_err(rs)?;
        capture::install(&mut options).map_err(rs)?;
        let keys = keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?;
        let scene = scene::open(&options.realize.hosts, CAMERA).map_err(rs)?;

        let machine =
            rsemu_core::machine::build(model.id, entry.source, &registry, &options).map_err(rs)?;
        let cpu = cores
            .last()
            .ok_or(Error::Unimplemented("the board has no ARM core"))?;
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let meters = ENTROPY
            .iter()
            .map(|path| machine.entropy_meter(path))
            .collect();
        let mut s = SeedSigner {
            model,
            machine,
            cpu,
            panel,
            surface,
            seen: u64::MAX,
            generation: 0,
            keys,
            scene,
            meters,
        };
        s.refresh();
        Ok(s)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            self.generation += 1;
        }
    }

    /// A debugger's read of a 32-bit word of the ARM's physical address
    /// space (no side effects on a peripheral that models them). `None`
    /// where nothing answers.
    pub fn peek32(&self, addr: u64) -> Option<u32> {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem")?;
        mem.read(addr, Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }
}

impl Wallet for SeedSigner {
    fn model(&self) -> &'static Model {
        self.model
    }

    fn run_for(&mut self, ns: u64) -> Result<()> {
        let r = self.machine.run_for(GlobalTime::from_nanos(ns)).map_err(rs);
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
        let InputEvent::Button { index, down } = ev else {
            return;
        };
        let labels = match self.model.input.first() {
            Some(Input::Buttons(l)) => *l,
            _ => return,
        };
        // The catalog's labels are the names rsemu's keypad layout gives the
        // HAT's switches.
        if let Some(name) = labels.get(usize::from(index)) {
            self.keys.press(name, down);
        }
    }

    /// SeedSigner reads its buttons by polling GPIO from Python; a press
    /// shorter than a pass of its loop is not seen (docs/wallets/seedsigner.md,
    /// *Buttons*).
    fn key_timing(&self) -> KeyTiming {
        KeyTiming {
            down_ns: 150_000_000,
            gap_ns: 250_000_000,
            settle_ns: 0,
        }
    }

    fn camera(&mut self, image: Option<CameraImage>) -> Result<()> {
        self.scene.show(image.map(CameraImage::into_rsemu));
        Ok(())
    }

    fn diag(&self) -> String {
        alloc::format!(
            "pc={:#010x} cpsr={:#010x} lr={:#010x} sp={:#010x}",
            self.cpu.pc(),
            self.cpu.cpsr(),
            self.cpu.reg(14),
            self.cpu.reg(13)
        )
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

    /// The machine: every device (the core, the SDRAM, the card with what
    /// the system wrote to it, the panel, the camera, the keys).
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
