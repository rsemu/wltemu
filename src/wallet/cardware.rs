//! Cardware (docs/wallets/cardware.md): rsemu's STM32H743 with the board
//! wiring in `machines/cardware.board`: the ST7735 TFT on SPI1, the OV2640
//! camera on the DCMI, the OPTIGA Trust M on I2C2, four buttons.
//!
//! Cardware publishes no image. The firmware (`cardware-wallet/
//! cardware-hardware`, MIT + Commons Clause) is built from source by the
//! user (docs/firmware.md, *Cardware*) and supplied as the raw flash image
//! the build's `objcopy -O binary` gives: linked at `0x08000000`, no
//! bootloader, no header. It is programmed there and the core comes out of
//! reset through it, as on the device.
//!
//! # The buttons: a declared stop-gap
//!
//! The firmware leaves PA0-PA3 as push-pull outputs driven low and reads a
//! press as a one in `GPIOA_IDR`: each button closes its pin to the supply
//! [?], which on silicon wins over the output stage. rsemu resolves a strong
//! high against a push-pull low as low (rsemu-core's `Wire::resolve_drives`)
//! and an output's `IDR` as its `ODR`, so a wired button would never be
//! seen (rsemu#310). Until rsemu models it, the board's `input`
//! sets the pin's output latch while a button is held (`GPIOA_BSRR`), which
//! is what `IDR` then reads. The difference the firmware could see is
//! `ODR`, which it never reads for these pins (main.cpp).

mod dcmi;
mod jpeg;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::entropy::EntropyMeter;
use rsemu_core::host::chardev::{CharPort, ports};
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_core::space::MemAttrs;
use rsemu_core::value::Width;
use rsemu_cpu_arm::v7m::ArmV7m;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_periph::camera::scene::{self, Scene};

use super::{CameraImage, Engine, EntropyCount, Frame, InputEvent, KeyTiming, Wallet};
use crate::board::Edit;
use crate::catalog::Model;
use crate::{Error, Result};

/// rsemu's MCU.
const MCU: &str = "stm32h743";
/// The wiring.
const FRAGMENT: &str = include_str!("../../machines/cardware.board");
/// The flash array: 2 MiB from `0x08000000`.
pub const FLASH_BASE: u32 = 0x0800_0000;
/// 2 MiB on the STM32H743VIT6.
pub const FLASH_SIZE: usize = 2 << 20;
/// The top of the AXI SRAM (`RAM_D1`, 512 KiB from `0x24000000`): the
/// initial stack of the CubeIDE linker script the firmware carries
/// (`STM32H743VITX_FLASH.ld`, `_estack`).
const INITIAL_SP: u32 = 0x2408_0000;
/// The scene the camera looks at (the fragment's `scene`).
const CAMERA: &str = "camera";
/// The TRNGs: the MCU's RNG and the OPTIGA's.
const ENTROPY: &[&str] = &["rng", "optiga"];
/// The layout of the board's save-state section.
const STATE_TAG: &str = "cardware/1";
/// The debug UART (USART1, PB14/PB15).
const UART: &str = "usart1";
/// UART output kept for [`Cardware::uart_log`], at most.
const LOG_KEEP: usize = 64 << 10;

/// The frame the firmware programs its OV2640 for: `OV2640_320x240_JPEG`
/// (ov2640.cpp), `IMAGE_WIDTH` x `IMAGE_HEIGHT` (main.cpp).
const FRAME: (u32, u32) = (320, 240);
/// The quality the board's JPEG stand-in encodes at ([`jpeg`]): low enough
/// that a frame of a QR code fits the firmware's 15 534-byte capture
/// buffer (`frame_buffer`, main.cpp), as the OV2640's own quantisation
/// (`QS`) keeps it there [?].
const JPEG_QUALITY: u8 = 50;

/// `GPIOA_BSRR` (RM0433 §11.4.7): GPIOA at `0x58020000`, BSRR at +0x18.
const GPIOA_BSRR: u64 = 0x5802_0018;

/// What the board changes inside the MCU file.
const EDITS: &[Edit] = &[
    // The LCD's select is a GPIO (PC4), so SPI1 drives real wires.
    Edit {
        find: "object spi1 \"stm32.spi-h7\" { clock = pclk2, link = \"transactional\", bus = spi1-bus }",
        replace: "object spi1 \"stm32.spi-h7\" { clock = pclk2, link = \"wired\" }",
        why: "the LCD on SPI1 with a GPIO chip select",
    },
    // I2C1 (the camera's SCCB) and I2C2 (the OPTIGA) carry parts that sit
    // on a transactional bus.
    Edit {
        find: "object i2c1 \"st.i2c-v2\" { clock = pclk1, link = \"wired\" }",
        replace: "object i2c1 \"st.i2c-v2\" { clock = pclk1, link = \"transactional\", bus = \"i2c1\" }",
        why: "the camera's SCCB on I2C1",
    },
    Edit {
        find: "object i2c2 \"st.i2c-v2\" { clock = pclk1, link = \"wired\" }",
        replace: "object i2c2 \"st.i2c-v2\" { clock = pclk1, link = \"transactional\", bus = \"i2c2\" }",
        why: "the OPTIGA Trust M on I2C2",
    },
    // The DCMI's registers behind the snapshot stop-gap ([`dcmi`],
    // rsemu#312), which the fragment declares and passes them through to.
    Edit {
        find: "map mem d2-ahb2 + 0x0000 size 0x2c  = dcmi ",
        replace: "map mem d2-ahb2 + 0x0000 size 0x2c  = dcmi-snapshot ",
        why: "the DCMI snapshot stop-gap in front of DCMI_BASE",
    },
];

/// Whether `bytes` looks like a Cardware flash image: a Cortex-M vector
/// table at offset 0 whose initial stack is the top of the AXI SRAM and
/// whose reset vector is a Thumb address in the image, and a size that
/// fits the flash. (The linker script's `_estack`, and where it puts the
/// code: `STM32H743VITX_FLASH.ld`.)
pub fn is_image(bytes: &[u8]) -> bool {
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (Some(sp), Some(reset)) = (word(0), word(4)) else {
        return false;
    };
    bytes.len() <= FLASH_SIZE
        && sp == INITIAL_SP
        && reset & 1 == 1
        && (FLASH_BASE..FLASH_BASE + bytes.len() as u32).contains(&(reset & !1))
}

/// The flash contents: the image from the base, the rest erased.
pub fn flash_image(bytes: &[u8]) -> Result<Vec<u8>> {
    if !is_image(bytes) {
        return Err(Error::BadImage(
            "not a Cardware flash image (vector table at 0x08000000, stack at 0x24080000)",
        ));
    }
    let mut flash = vec![0xFFu8; FLASH_SIZE];
    flash[..bytes.len()].copy_from_slice(bytes);
    Ok(flash)
}

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

pub(crate) fn open(model: &'static Model, bytes: &[u8], engine: Engine) -> Result<Box<dyn Wallet>> {
    Ok(Box::new(Cardware::build(model, bytes, engine)?))
}

/// A running Cardware.
pub struct Cardware {
    model: &'static Model,
    machine: Machine,
    cpu: Arc<ArmV7m>,
    panel: PanelScanout,
    surface: Surface,
    seen: u64,
    generation: u64,
    scene: Arc<Scene>,
    uart: Arc<CharPort>,
    log: Vec<u8>,
    meters: Vec<Option<Arc<EntropyMeter>>>,
}

impl core::fmt::Debug for Cardware {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Cardware")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Cardware {
    /// Build the board with `bytes` in its flash.
    pub fn build(model: &'static Model, bytes: &[u8], engine: Engine) -> Result<Cardware> {
        let flash = flash_image(bytes)?;
        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(MCU).ok_or(Error::Unimplemented(
            "rsemu was built without the STM32H743",
        ))?;
        let source = crate::board::compose_with(entry.source, EDITS, model.id, FRAGMENT)?;

        let cores: Arc<Captured<ArmV7m>> = Arc::new(Captured::new());
        let kept = Arc::clone(&cores);
        let mut registry = cat.registry().clone();
        let mut classes = cat.classes().clone();
        let mut bindings = cat.bindings().clone();
        let shims: Arc<Captured<dcmi::Shim>> = Arc::new(Captured::new());
        dcmi::install(
            &mut registry,
            &mut classes,
            &mut bindings,
            Arc::clone(&shims),
        )
        .map_err(rs)?;
        bindings.replace("cpu.arm.v7m", move |props| {
            let cpu = Arc::new(crate::board::cortex_m(props, engine)?);
            kept.push(&cpu);
            Ok(cpu)
        });
        let mut options = BuildOptions::new()
            .with_classes(classes)
            .with_bindings(bindings)
            .with_includes(cat.includes());
        options.realize.media.insert("firmware", flash);
        capture::install(&mut options).map_err(rs)?;
        let scene = scene::open(&options.realize.hosts, CAMERA).map_err(rs)?;
        let uart = ports::open(&options.realize.hosts, UART).map_err(rs)?;

        let machine =
            rsemu_core::machine::build(model.id, &source, &registry, &options).map_err(rs)?;
        let cpu = cores
            .last()
            .ok_or(Error::Unimplemented("the board has no Cortex-M core"))?;
        if !shims.last().is_some_and(|s| s.attach(&machine, "dcmi")) {
            return Err(Error::Unimplemented("the DCMI's register block"));
        }
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let meters = ENTROPY
            .iter()
            .map(|path| machine.entropy_meter(path))
            .collect();
        let mut c = Cardware {
            model,
            machine,
            cpu,
            panel,
            surface,
            seen: u64::MAX,
            generation: 0,
            scene,
            uart,
            log: Vec::new(),
            meters,
        };
        c.refresh();
        Ok(c)
    }

    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            self.generation += 1;
        }
        let out = self.uart.drain();
        if !out.is_empty() {
            self.log.extend_from_slice(&out);
            if self.log.len() > LOG_KEEP {
                let cut = self.log.len() - LOG_KEEP;
                self.log.drain(..cut);
            }
        }
    }

    /// What the firmware printed on its debug UART (USART1) lately.
    pub fn uart_log(&self) -> &[u8] {
        &self.log
    }

    /// A debugger's read of a word of the MCU's address space.
    pub fn peek32(&self, addr: u32) -> Option<u32> {
        let mem = self.machine.space("mem")?;
        mem.read(u64::from(addr), Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }

    /// The button stop-gap (module docs): button `index` (BTN_1 - BTN_4,
    /// PA0 - PA3) held or let go.
    fn button(&self, index: u8, down: bool) {
        if index > 3 {
            return;
        }
        let bit = 1u64 << index;
        let value = if down { bit } else { bit << 16 };
        if let Some(mem) = self.machine.space("mem") {
            let _ = mem.write(GPIOA_BSRR, Width::U32, value, MemAttrs::DEFAULT);
        }
    }
}

impl Wallet for Cardware {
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
        if let InputEvent::Button { index, down } = ev {
            self.button(index, down);
        }
    }

    fn key_timing(&self) -> KeyTiming {
        KEY_TIMING
    }

    /// The picture is encoded here, at the frame size the firmware sets,
    /// and the sensor shown the JPEG ([`jpeg`], a declared stop-gap for
    /// rsemu#311):
    /// rsemu's OV2640 sends nothing in JPEG mode for a scene that is not
    /// one. With no picture the lens sees black, which the sensor's JPEG
    /// engine still encodes.
    fn camera(&mut self, image: Option<CameraImage>) -> Result<()> {
        let scene = image.map(CameraImage::into_rsemu);
        let bytes = jpeg::encode(scene.as_ref(), FRAME.0, FRAME.1, JPEG_QUALITY);
        self.scene.show(Some(rsemu_dev_periph::camera::Image::jpeg(
            FRAME.0, FRAME.1, bytes,
        )));
        Ok(())
    }

    fn diag(&self) -> String {
        let (faults, addr) = self.cpu.bus_faults();
        let mut s = alloc::format!(
            "pc={:#010x} xpsr={:#010x} sp={:#010x} lr={:#010x} bus-faults={faults}",
            self.cpu.pc(),
            self.cpu.xpsr(),
            self.cpu.reg(13),
            self.cpu.reg(14)
        );
        if faults > 0 {
            s += &alloc::format!(" (last at {addr:#010x})");
        }
        let (cfsr, hfsr, bfar) = self.cpu.with_sys(|sys| (sys.cfsr, sys.hfsr, sys.bfar));
        if cfsr | hfsr != 0 {
            s += &alloc::format!(" cfsr={cfsr:#010x} hfsr={hfsr:#010x} bfar={bfar:#010x}");
        }
        s += &crate::board::jit_diag(&self.cpu);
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

    /// The machine: every device (the core, RAM, the flash, the panel, the
    /// camera, the OPTIGA's store, the button latches in `GPIOA_ODR`). The
    /// UART log is what the front end has seen, not state.
    fn save_board(&self) -> Result<Vec<u8>> {
        crate::wallet::state::board_section(STATE_TAG, &self.machine, |_| Ok(()))
    }

    fn load_board(&mut self, bytes: &[u8]) -> Result<()> {
        crate::wallet::state::load_board_section(STATE_TAG, bytes, &mut self.machine, |_| Ok(()))?;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }

    fn power_cycle(&mut self) -> Result<()> {
        self.machine.reset(rsemu_core::device::ResetKind::Cold);
        self.refresh();
        Ok(())
    }
}

/// How a press is made. The firmware polls the buttons once every pass of
/// its main loop (`HAL_Delay(10)`, then the screen's handler, main.cpp)
/// and acts on every pass that sees one down, so a person's 80 ms press
/// moves the main menu several rows: held 15 ms, a little over one idle
/// pass, it is seen once. Most handlers then redraw and sleep 100-150 ms
/// (`HAL_Delay`) without looking at the buttons, so the next press waits
/// 250 ms.
const KEY_TIMING: KeyTiming = KeyTiming {
    down_ns: 15_000_000,
    gap_ns: 250_000_000,
    settle_ns: 0,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn image(sp: u32, reset: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..4].copy_from_slice(&sp.to_le_bytes());
        b[4..8].copy_from_slice(&reset.to_le_bytes());
        b
    }

    #[test]
    fn recognises_the_vector_table() {
        assert!(is_image(&image(INITIAL_SP, 0x0800_0101)));
        // Not Thumb, outside the image, another stack.
        assert!(!is_image(&image(INITIAL_SP, 0x0800_0100)));
        assert!(!is_image(&image(INITIAL_SP, 0x0802_0001)));
        assert!(!is_image(&image(0x2002_0000, 0x0800_0101)));
        assert!(!is_image(&[0u8; 4]));
    }

    #[test]
    fn flash_is_the_image_then_erased() {
        let img = image(INITIAL_SP, 0x0800_0101);
        let flash = flash_image(&img).unwrap();
        assert_eq!(flash.len(), FLASH_SIZE);
        assert_eq!(&flash[..img.len()], &img[..]);
        assert!(flash[img.len()..].iter().all(|&b| b == 0xFF));
    }
}
