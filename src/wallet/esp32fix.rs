//! **Stop-gap for rsemu#287**: an ESP32 flash's dual-I/O and quad-I/O reads,
//! with their address put back where ESP-IDF put it. Shared by every board
//! built on rsemu's `esp32` machine (the Jade v1.0 and v1.1,
//! docs/wallets/jade.md; LNbits' T-Display, docs/wallets/lnbits.md).
//!
//! ESP-IDF reads an ESP32's flash in DIO or QIO mode (`BBh`, `EBh`) with a
//! 28-bit address phase: the 24-bit address and the first four of the
//! read's mode bits (`hal/spi_flash_hal_common.inc`, "On ESP32 (QIO) ...
//! addr_bitlen: 24 + 4 = 28"; `hal/esp32/include/hal/spi_flash_ll.h`,
//! `spi_flash_ll_set_usr_address`: `addr << (32 - bit_len) | padding_ones`;
//! ESP-IDF, Apache-2.0, read as data). rsemu's `esp32.spi` (0.2.3) sends the
//! 28 bits as four bytes taken right-aligned, so the part sees
//! `[A >> 20, A >> 12, A >> 4, (A << 4) | mode]` where it should see
//! `[A >> 16, A >> 8, A]` and then the mode bits: every `esp_flash_read`
//! reads a sixteenth of the way into the flash, while page programs, erases
//! and the cache land where they should. Nothing an ESP-IDF app keeps in NVS
//! or SPIFFS reads back, and an app's image check fails.
//!
//! The board moves its `flash.spinor` to a bus of its own (`flash-part`) and
//! puts this part on the controllers' bus (`flash`) in its place
//! ([`FLASH_EDIT`]). Every frame passes through unchanged except a
//! `BBh`/`EBh` read's: its four address bytes are taken back to the address
//! and sent on as the three the part expects (W25Q32JV datasheet §8.2.10,
//! §8.2.12), then the part's mode and dummy clocks are made up — four on two
//! lines for `BBh`, six on four for `EBh` (§8.1.3; rsemu's `flash.spinor`
//! counts them in clocks): with whatever dummy bytes the controller clocks
//! wide (ESP-IDF's remaining mode bits and its input-delay compensation,
//! which rsemu sends only in whole bytes), then, at the first data byte,
//! mode bytes of ones (no continuous-read mode, as ESP-IDF intends) for the
//! clocks still missing. The mapping side ([`SpiSlave::memory`]) is the
//! part's own. Same timing: nothing here takes time.
//!
//! Tied to rsemu-dev-esp32 0.2.3: a release that fixes rsemu#287 sends the
//! right bytes, which this would then shift, so this file goes when that
//! release is taken.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use core::fmt;

use rsemu_bus::spi::{ChipSelect, Format, Lines, MemoryArray, SpiBus, SpiSlave, buses};
use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind};
use rsemu_core::machine::Bindings;
use rsemu_core::machine::realize::Instance;
use rsemu_core::machine::validate::{ClassSchema, ClassTable, PropSchema};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::sync::{LockRank, Mutex};

use crate::board::Edit;

pub(crate) mod rom;
#[cfg(feature = "jade")]
pub(crate) mod s3dma;
#[cfg(feature = "jade")]
pub(crate) mod s3sens;

/// The class name a machine description writes.
pub(crate) const CLASS_NAME: &str = "wltemu.esp32-flash-read-fix";

/// The edit to rsemu's `esp32` machine that puts this part in front of the
/// flash: the `flash.spinor` on `flash-part`, this on `flash` at its chip
/// select.
pub(crate) const FLASH_EDIT: Edit = Edit {
    find: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash\", cs = 0, image = \"flash\" }\n",
    replace: "  object flash \"flash.spinor\" { size = flash-size, bus = \"flash-part\", cs = 0, image = \"flash\" }\n  \
              # Stop-gap for rsemu#287: DIO/QIO read addresses (src/wallet/esp32fix.rs).\n  \
              object flashfix \"wltemu.esp32-flash-read-fix\" { bus = \"flash\", flash = \"flash-part\", cs = 0 }\n",
    why: "the flash part sits behind the read-address stop-gap (rsemu#287, esp32fix.rs)",
};

/// The snapshot chunk version (nothing is saved: a frame starts and ends
/// inside one controller register write).
const STATE_VERSION: u32 = 1;

/// Fast Read Dual I/O and Fast Read Quad I/O.
const FAST_READ_DUAL_IO: u8 = 0xBB;
const FAST_READ_QUAD_IO: u8 = 0xEB;

/// Where a frame is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The first byte: the command.
    Command,
    /// A dual or quad read's address bytes, held back.
    Address,
    /// A dual or quad read's mode and dummy clocks: `need` still owed to
    /// the part, made up on `lines`.
    Mode { need: u8, lines: Lines },
    /// Everything else goes straight through.
    Through,
}

#[derive(Debug)]
struct State {
    phase: Phase,
    /// The read's command, while its address is held.
    cmd: u8,
    addr: [u8; 4],
    held: usize,
    lines: Lines,
}

impl State {
    const fn new() -> State {
        State {
            phase: Phase::Command,
            cmd: 0,
            addr: [0; 4],
            held: 0,
            lines: Lines::SINGLE,
        }
    }
}

/// The part between the controllers and the flash.
struct Fix {
    /// The flash's own bus, and its chip select there.
    part: Arc<SpiBus>,
    cs: ChipSelect,
    state: Mutex<State>,
}

impl fmt::Debug for Fix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Esp32FlashReadFix").finish_non_exhaustive()
    }
}

/// The four bytes the controller sent for a 28-bit phase, back to the
/// 24-bit address.
fn address(sent: [u8; 4]) -> u32 {
    u32::from_be_bytes(sent) >> 4
}

/// The mode and dummy clocks a W25Q takes after the address of `cmd`, and
/// the lines they run on (W25Q32JV §8.1.3, Table 2: `BBh` its `M7-M0` on two
/// lines; `EBh` its `M7-M0` and four dummy clocks on four).
fn mode_clocks(cmd: u8) -> (u8, Lines) {
    if cmd == FAST_READ_QUAD_IO {
        (6, Lines::QUAD)
    } else {
        (4, Lines::DUAL)
    }
}

impl Fix {
    fn inner(&self) -> Option<Arc<dyn SpiSlave>> {
        self.part.slave(self.cs)
    }
}

impl SpiSlave for Fix {
    fn format(&self) -> Format {
        self.inner().map_or(Format::DEFAULT, |p| p.format())
    }

    fn select(&self, selected: bool) {
        let Some(part) = self.inner() else {
            return;
        };
        let (held, addr, lines) = {
            let mut s = self.state.lock();
            let r = (
                if s.phase == Phase::Address { s.held } else { 0 },
                s.addr,
                s.lines,
            );
            *s = State::new();
            r
        };
        // A frame cut short in its address: what was held goes on as sent.
        if !selected {
            for &b in &addr[..held] {
                part.transfer_wide(u32::from(b), lines);
            }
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
        let mut s = self.state.lock();
        match s.phase {
            Phase::Command => {
                let cmd = mosi as u8;
                s.phase = if matches!(cmd, FAST_READ_DUAL_IO | FAST_READ_QUAD_IO) {
                    s.cmd = cmd;
                    s.held = 0;
                    Phase::Address
                } else {
                    Phase::Through
                };
                drop(s);
                part.transfer_wide(mosi, lines)
            }
            Phase::Address => {
                let at = s.held;
                s.addr[at] = mosi as u8;
                s.held += 1;
                s.lines = lines;
                if s.held < 4 {
                    // The controller ignores what comes back in the address
                    // phase.
                    return u32::MAX;
                }
                let a = address(s.addr);
                let (need, wide) = mode_clocks(s.cmd);
                s.held = 0;
                s.phase = Phase::Mode { need, lines: wide };
                drop(s);
                let mut last = u32::MAX;
                for b in [(a >> 16) as u8, (a >> 8) as u8, a as u8] {
                    last = part.transfer_wide(u32::from(b), lines);
                }
                last
            }
            Phase::Mode { need, lines: wide } if lines.count() > 1 => {
                // A dummy byte the controller clocks wide: the part counts
                // its clocks.
                let need = need.saturating_sub(8 / lines.count());
                s.phase = if need == 0 {
                    Phase::Through
                } else {
                    Phase::Mode { need, lines: wide }
                };
                drop(s);
                part.transfer_wide(mosi, lines)
            }
            Phase::Mode { need, lines: wide } => {
                // The data phase has begun with clocks still owed: mode
                // bytes of ones make them up first.
                s.phase = Phase::Through;
                drop(s);
                let mut owed = need;
                while owed > 0 {
                    part.transfer_wide(0xFF, wide);
                    owed = owed.saturating_sub(8 / wide.count());
                }
                part.transfer_wide(mosi, lines)
            }
            Phase::Through => {
                drop(s);
                part.transfer_wide(mosi, lines)
            }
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

/// The device the machine holds.
struct Part {
    fix: Arc<Fix>,
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fix.fmt(f)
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
        let fix = Arc::new(Fix {
            part: buses::attach(props, &flash)?,
            cs,
            state: Mutex::with_rank(LockRank::DEVICE, State::new()),
        });
        buses::attach(props, &bus)?.attach(cs, Arc::clone(&fix) as Arc<dyn SpiSlave>)?;
        Ok(Part { fix })
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#287: an ESP32 DIO/QIO flash read's 28-bit address phase, sent as the flash expects",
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
        *self.fix.state.lock() = State::new();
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
        // ESP-IDF's register for A at 28 bits is (A << 4 | mode) << 4 | 0xF;
        // rsemu sends its top 28 bits right-aligned in four bytes.
        for a in [0x29_1234u32, 0x00_a1_80, 0x3f_f0_10, 0xff_ff_ff] {
            let v = (a << 4) | 0xF;
            assert_eq!(address(v.to_be_bytes()), a);
        }
    }

    #[test]
    fn mode_clocks_per_read() {
        assert_eq!(mode_clocks(FAST_READ_DUAL_IO), (4, Lines::DUAL));
        assert_eq!(mode_clocks(FAST_READ_QUAD_IO), (6, Lines::QUAD));
    }

    /// A part that records what reaches it: (byte, lines).
    #[derive(Debug)]
    struct Probe(Mutex<alloc::vec::Vec<(u8, u8)>>);

    impl SpiSlave for Probe {
        fn format(&self) -> Format {
            Format::DEFAULT
        }
        fn select(&self, _selected: bool) {}
        fn transfer(&self, mosi: u32) -> u32 {
            self.transfer_wide(mosi, Lines::SINGLE)
        }
        fn transfer_wide(&self, mosi: u32, lines: Lines) -> u32 {
            self.0.lock().push((mosi as u8, lines.count()));
            0
        }
    }

    /// `frame` (byte, lines) through a [`Fix`]: what the part received.
    fn through(frame: &[(u8, u8)]) -> alloc::vec::Vec<(u8, u8)> {
        let probe = Arc::new(Probe(Mutex::with_rank(
            LockRank::DEVICE,
            alloc::vec::Vec::new(),
        )));
        let part = Arc::new(SpiBus::new());
        part.attach(ChipSelect(0), Arc::clone(&probe) as Arc<dyn SpiSlave>)
            .unwrap();
        let fix = Fix {
            part,
            cs: ChipSelect(0),
            state: Mutex::with_rank(LockRank::DEVICE, State::new()),
        };
        fix.select(true);
        for &(b, l) in frame {
            fix.transfer_wide(u32::from(b), Lines(l));
        }
        fix.select(false);
        probe.0.lock().clone()
    }

    /// The four bytes rsemu 0.2.3 sends for `a`'s 28-bit phase.
    fn sent(a: u32) -> [(u8, u8); 4] {
        ((a << 4) | 0xF).to_be_bytes().map(|b| (b, 1))
    }

    #[test]
    fn a_dual_read_with_a_wide_dummy_byte() {
        // Arduino-ESP32 (LNbits): one dummy byte on two lines follows.
        let mut f = alloc::vec![(0xBB, 1)];
        f.extend(sent(0x12_3456));
        f.extend([(0, 2), (0, 1), (0, 1)]);
        assert_eq!(
            through(&f),
            [
                (0xBB, 1),
                (0x12, 1),
                (0x34, 1),
                (0x56, 1),
                (0, 2),
                (0, 1),
                (0, 1)
            ]
        );
    }

    #[test]
    fn a_dual_read_with_no_dummy_byte() {
        // ESP-IDF 5 at Jade's clock: the data follows the address at once;
        // the mode byte is made up on two lines.
        let mut f = alloc::vec![(0xBB, 1)];
        f.extend(sent(0x00_a180));
        f.extend([(0, 1), (0, 1)]);
        assert_eq!(
            through(&f),
            [
                (0xBB, 1),
                (0x00, 1),
                (0xa1, 1),
                (0x80, 1),
                (0xFF, 2),
                (0, 1),
                (0, 1)
            ]
        );
    }

    #[test]
    fn a_quad_read_is_topped_up() {
        // Two dummy bytes on four lines (four clocks): two clocks owed.
        let mut f = alloc::vec![(0xEB, 1)];
        f.extend(sent(0x3f_f010));
        f.extend([(0, 4), (0, 4), (0, 1)]);
        assert_eq!(
            through(&f),
            [
                (0xEB, 1),
                (0x3f, 1),
                (0xf0, 1),
                (0x10, 1),
                (0, 4),
                (0, 4),
                (0xFF, 4),
                (0, 1)
            ]
        );
    }

    #[test]
    fn other_frames_pass_through() {
        let f = [(0x03, 1), (1, 1), (2, 1), (3, 1), (0, 1)];
        assert_eq!(through(&f), f);
        // A read cut short in its address goes on as sent.
        let f = [(0xBB, 1), (1, 1), (2, 1)];
        assert_eq!(through(&f), f);
    }
}
