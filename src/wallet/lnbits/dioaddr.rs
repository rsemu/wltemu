//! **Stop-gap for rsemu#287**: the address of an ESP32 dual-I/O flash read,
//! put back where ESP-IDF put it.
//!
//! rsemu's `esp32.spi` (0.2.3) sends a user-mode address phase that is not a
//! whole number of bytes as if the value were right-aligned in whole bytes.
//! ESP-IDF on the ESP32 reads a DIO flash with `BBh` and a 28-bit address
//! phase, the 24-bit address and the four continuous-mode bits
//! (`hal/spi_flash_hal_common.inc`, `spi_flash_hal_configure_host_io_mode`;
//! `hal/esp32/include/hal/spi_flash_ll.h`, `spi_flash_ll_set_usr_address`:
//! `addr << (32 - bit_len) | padding_ones`; Apache-2.0, read as data), so the
//! flash sees `[A >> 20, A >> 12, A >> 4, (A << 4) | 0xF]` where the part
//! should see `[A >> 16, A >> 8, A, 0xFx]`, and reads 1/16th of the way into
//! itself. Nothing an Arduino-ESP32 app stores in SPIFFS or NVS reads back,
//! and its app-image check (`esp_partition_get_sha256`) fails.
//!
//! Until rsemu sends the phase MSB-first, this part sits between the SPI
//! controllers and the flash (the flash moved to a bus of its own, the
//! controllers' bus ending here; machines/lnbits-tdisplay.board): every frame
//! passes through unchanged, except a `BBh` frame's four address-phase bytes,
//! which are taken back to the address and sent on as the three address
//! bytes the W25Q's Fast Read Dual I/O expects (W25Q32JV datasheet §8.2.10);
//! the dummy cycles the controller clocks next, on two lines, are the rest
//! of the mode byte, and reach the part as its four mode clocks, so the data
//! starts where the controller reads it. Same timing. Every `BBh`
//! frame an ESP-IDF app on the ESP32 sends has the 28-bit phase; the cache
//! reads the array through [`SpiSlave::memory`], which passes through.
//! Quad I/O (`EBh`) is not rewritten: no Bowser board uses QIO flash.
//!
//! Delete this file when rsemu#287 is fixed in a released `rsemu-dev-esp32`.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use rsemu_bus::spi::{ChipSelect, Format, Lines, MemoryArray, SpiBus, SpiSlave, buses};
use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind};
use rsemu_core::machine::Bindings;
use rsemu_core::machine::realize::Instance;
use rsemu_core::machine::validate::{ClassSchema, ClassTable, PropSchema};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::sync::{LockRank, Mutex};

/// The class name a machine description writes.
pub const CLASS_NAME: &str = "wltemu.esp32-dio-address";

/// The snapshot chunk version (nothing is saved: a frame starts and ends
/// inside one controller register write).
const STATE_VERSION: u32 = 1;

/// Fast Read Dual I/O.
const FAST_READ_DUAL_IO: u8 = 0xBB;

/// Where a frame is.
#[derive(Debug, Default)]
struct Frame {
    /// Words exchanged since the chip select fell.
    words: usize,
    /// A `BBh` frame: its address-phase bytes so far, held back.
    held: Option<Vec<(u8, Lines)>>,
}

/// The part between the controllers and the flash.
struct Shim {
    /// The flash's own bus, and its chip select there.
    flash: Arc<SpiBus>,
    cs: ChipSelect,
    frame: Mutex<Frame>,
}

impl fmt::Debug for Shim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Esp32DioAddress").finish_non_exhaustive()
    }
}

impl Shim {
    fn inner(&self) -> Option<Arc<dyn SpiSlave>> {
        self.flash.slave(self.cs)
    }
}

/// The four bytes the controller sent for `A`, back to `A`.
fn address(b: [u8; 4]) -> u32 {
    (u32::from(b[0]) << 20)
        | (u32::from(b[1]) << 12)
        | (u32::from(b[2]) << 4)
        | u32::from(b[3] >> 4)
}

impl SpiSlave for Shim {
    fn format(&self) -> Format {
        self.inner().map_or(Format::DEFAULT, |s| s.format())
    }

    fn select(&self, selected: bool) {
        *self.frame.lock() = Frame::default();
        if let Some(s) = self.inner() {
            s.select(selected);
        }
    }

    fn transfer(&self, mosi: u32) -> u32 {
        self.transfer_wide(mosi, Lines::SINGLE)
    }

    fn transfer_wide(&self, mosi: u32, lines: Lines) -> u32 {
        let Some(inner) = self.inner() else {
            return u32::MAX;
        };
        let forward = {
            let mut f = self.frame.lock();
            f.words += 1;
            if f.words == 1 {
                if mosi as u8 == FAST_READ_DUAL_IO {
                    f.held = Some(Vec::new());
                }
                None
            } else if let Some(held) = f.held.as_mut() {
                held.push((mosi as u8, lines));
                if held.len() < 4 {
                    // Nothing comes back while the address goes out.
                    return u32::from(u8::MAX);
                }
                let got: Vec<(u8, Lines)> = f.held.take().unwrap_or_default();
                let a = address([got[0].0, got[1].0, got[2].0, got[3].0]);
                // The fourth byte is the mode nibble alone; the dummy byte
                // the controller sends next (its dummy cycles on two lines)
                // is the rest of the mode byte, and reaches the part as such.
                Some([
                    ((a >> 16) as u8, got[0].1),
                    ((a >> 8) as u8, got[1].1),
                    (a as u8, got[2].1),
                ])
            } else {
                None
            }
        };
        match forward {
            Some(bytes) => {
                let mut last = u32::MAX;
                for (b, l) in bytes {
                    last = inner.transfer_wide(u32::from(b), l);
                }
                last
            }
            None => inner.transfer_wide(mosi, lines),
        }
    }

    fn peek(&self) -> u32 {
        self.inner().map_or(u32::MAX, |s| s.peek())
    }

    fn memory(&self) -> Option<MemoryArray> {
        self.inner().and_then(|s| s.memory())
    }
}

/// The device the machine holds.
struct Part {
    shim: Arc<Shim>,
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.shim.fmt(f)
    }
}

impl Part {
    fn new(props: &Props) -> rsemu_core::Result<Part> {
        let mut r = props.reader();
        let bus: String = r.require_str("bus")?.to_string();
        let flash: String = r.require_str("flash")?.to_string();
        let cs: u64 = r.or("cs", 0)?;
        r.finish()?;
        let cs = ChipSelect(u8::try_from(cs).map_err(|_| {
            rsemu_core::Error::Property(alloc::format!("{CLASS_NAME}: cs {cs} is out of range"))
        })?);
        let shim = Arc::new(Shim {
            flash: buses::attach(props, &flash)?,
            cs,
            frame: Mutex::with_rank(LockRank::DEVICE, Frame::default()),
        });
        buses::attach(props, &bus)?.attach(cs, Arc::clone(&shim) as Arc<dyn SpiSlave>)?;
        Ok(Part { shim })
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#287: an ESP32 DIO flash read's 28-bit address phase, sent as the flash expects",
    properties: &[
        PropertySpec {
            name: "bus",
            kind: ValueKind::Str,
            required: true,
            summary: "the SPI controllers' bus, which this part answers on",
        },
        PropertySpec {
            name: "flash",
            kind: ValueKind::Str,
            required: true,
            summary: "the flash's own bus",
        },
        PropertySpec {
            name: "cs",
            kind: ValueKind::Uint,
            required: false,
            summary: "the flash's chip select, on both buses",
        },
    ],
    construct: |props| Ok(Box::new(Part::new(props)?)),
};

impl Device for Part {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, _kind: ResetKind) {
        *self.shim.frame.lock() = Frame::default();
    }
}

impl Instance for Part {}

/// Add the class to a build.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(
        ClassSchema::new(CLASS_NAME)
            .prop(PropSchema::new("bus", ValueKind::Str).required())
            .prop(PropSchema::new("flash", ValueKind::Str).required())
            .prop(PropSchema::new("cs", ValueKind::Uint)),
    );
    bindings.bind(CLASS_NAME, |props| Ok(Arc::new(Part::new(props)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_comes_back() {
        // ESP-IDF's register for A = 0x29_1234 at 28 bits is A << 4 | 0xF;
        // rsemu sends it right-aligned in four bytes.
        let a = 0x29_1234u32;
        let v = (a << 4) | 0xF;
        let sent = [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8];
        assert_eq!(address(sent), a);
    }
}
