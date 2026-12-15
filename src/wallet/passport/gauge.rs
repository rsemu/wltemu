//! `passport.bq27520`: the Batch 2 board's fuel gauge, TI's BQ27520-G4 (U27
//! on I2C2 at 0x55), at its standard-command protocol. **A declared
//! STOP-GAP** for [rsemu#277](https://github.com/rsemu/rsemu/issues/277)
//! (a BQ27520-G4 model in rsemu): no Impedance Track, no data flash, a
//! battery that stays where the board's properties put it.
//!
//! The protocol is the data sheet's (TI SLUSB09, *bq27520-G4 System-Side
//! Impedance Track Fuel Gauge*, §"Standard Data Commands" and §"Control():
//! 0x00/0x01"): each standard command is a pair of register addresses
//! holding a little-endian 16-bit value; a write sets the register pointer
//! and a read returns bytes from it on, the pointer advancing. A
//! `Control()` subcommand is written to 0x00 and 0x01 and its answer read
//! back from 0x00.
//!
//! What the firmware reads (v2.4.0, from the image's code: its gauge
//! driver around `0x08083FF8`, all `HAL_I2C_Mem_Read`/`Mem_Write` at 0xAA
//! with a one-byte register address): `Control(DEVICE_TYPE)` against
//! 0x0520; `Control(CONTROL_STATUS)` for `SS`, then `Control(SEALED)` when
//! it is clear; `Temperature()` 0x06; `Voltage()` 0x08 (taken when at most
//! 6000 mV); `Flags()` 0x0A for `BAT_DET` (bit 3); the capacities 0x0C,
//! 0x0E, 0x10, 0x12 and `DesignCapacity()` 0x2E; `StateOfCharge()` 0x20
//! (taken when at most 100); `OperationConfiguration()` 0x2C.
//!
//! Modelled: those commands and the rest of the standard set as constants
//! of one battery (`soc`, `voltage-mv`, `current-ma`, `temperature-dk`,
//! `design-mah` [?]: what a unit's cell reads is not known), `CONTROL_STATUS`,
//! `DEVICE_TYPE`, `FW_VERSION` [?], `HW_VERSION` [?] and `SEALED`. **Not
//! modelled**: the gauge's learning and its timing, data flash
//! (`DataFlashClass()`, `BlockData()`: reads 0), the other subcommands
//! (answer 0), the `SOC_INT` and `BAT_LOW` outputs, charging (the
//! BQ25050's `CHG_STAT_B` is not modelled either).

use alloc::boxed::Box;
use alloc::sync::Arc;

use rsemu_bus::i2c::{Ack, Address, Direction, I2cBus, I2cSlave, buses};
use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind};
use rsemu_core::machine::validate::{ClassSchema, PropSchema};
use rsemu_core::machine::{Bindings, Instance};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::state::{ChunkReader, ChunkWriter, Sink, Source};
use rsemu_core::sync::{LockRank, Mutex};

/// The class name a board file writes.
pub const CLASS_NAME: &str = "passport.bq27520";

/// The gauge's seven-bit address (SLUSB09: 0xAA/0xAB on the wire).
const ADDRESS: u8 = 0x55;

/// `Control()` subcommands (SLUSB09, *Control() Subcommands*).
const CONTROL_STATUS: u16 = 0x0000;
const DEVICE_TYPE: u16 = 0x0001;
const FW_VERSION: u16 = 0x0002;
const HW_VERSION: u16 = 0x0003;
const SEALED: u16 = 0x0020;

/// `DEVICE_TYPE`'s answer for the bq27520 (SLUSB09; the firmware checks it).
const TYPE_BQ27520: u16 = 0x0520;
/// `FW_VERSION` and `HW_VERSION` [?]: G4's firmware 3.29 as BCD, hardware 0x60.
const FW_VERSION_G4: u16 = 0x0329;
const HW_VERSION_G4: u16 = 0x0060;

/// `CONTROL_STATUS` bits: `SS` (sealed) and `INITCOMP` (initialisation done).
const SS: u16 = 1 << 13;
const INITCOMP: u16 = 1 << 7;

/// `Flags()` bits: `BAT_DET` (a cell is in), `DSG` (discharging).
const BAT_DET: u16 = 1 << 3;
const DSG: u16 = 1 << 0;

/// The battery the gauge reports.
#[derive(Debug, Clone, Copy)]
struct Battery {
    soc: u16,
    voltage_mv: u16,
    current_ma: i16,
    temperature_dk: u16,
    design_mah: u16,
}

impl Battery {
    /// The standard command at `cmd` (its even address), as the data sheet's
    /// units give it.
    fn standard(&self, cmd: u8) -> u16 {
        let full = self.design_mah;
        let remaining = (u32::from(full) * u32::from(self.soc) / 100) as u16;
        let discharging = self.current_ma < 0;
        let draw = self.current_ma.unsigned_abs().max(1);
        let to_empty = if discharging {
            (u32::from(remaining) * 60 / u32::from(draw)).min(0xFFFE) as u16
        } else {
            0xFFFF
        };
        match cmd {
            0x06 => self.temperature_dk,
            0x08 => self.voltage_mv,
            0x0A => BAT_DET | if discharging { DSG } else { 0 },
            0x0C | 0x10 => remaining,
            0x0E | 0x12 => full,
            0x14 | 0x22 => self.current_ma as u16,
            0x16 => to_empty,
            // StateOfHealth: 100 %, its status "good" [?].
            0x1C => 0x0364,
            0x20 => self.soc,
            0x28 => self.temperature_dk,
            0x2E => full,
            _ => 0,
        }
    }
}

#[derive(Debug)]
struct State {
    /// The register pointer.
    at: u8,
    /// Whether the transfer under way is a write that has set the pointer.
    pointed: bool,
    /// The subcommand written so far to 0x00/0x01.
    sub: u16,
    /// What 0x00/0x01 read back.
    answer: u16,
    sealed: bool,
}

/// The I2C face.
#[derive(Debug)]
struct Target {
    battery: Battery,
    state: Mutex<State>,
}

impl Target {
    fn byte(&self, s: &State, at: u8) -> u8 {
        let word = if at < 2 {
            s.answer
        } else {
            self.battery.standard(at & !1)
        };
        word.to_le_bytes()[usize::from(at & 1)]
    }

    fn control(s: &mut State) {
        s.answer = match s.sub {
            CONTROL_STATUS => INITCOMP | if s.sealed { SS } else { 0 },
            DEVICE_TYPE => TYPE_BQ27520,
            FW_VERSION => FW_VERSION_G4,
            HW_VERSION => HW_VERSION_G4,
            SEALED => {
                s.sealed = true;
                0
            }
            _ => 0,
        };
    }
}

impl I2cSlave for Target {
    fn address(&self, address: Address, dir: Direction) -> Ack {
        if address != Address::Seven(ADDRESS) {
            return Ack::Nack;
        }
        let mut s = self.state.lock();
        s.pointed = dir == Direction::Read;
        Ack::Ack
    }

    fn write(&self, byte: u8) -> Ack {
        let mut s = self.state.lock();
        if !s.pointed {
            s.at = byte;
            s.pointed = true;
            return Ack::Ack;
        }
        match s.at {
            0x00 => s.sub = (s.sub & 0xFF00) | u16::from(byte),
            0x01 => {
                s.sub = (s.sub & 0x00FF) | (u16::from(byte) << 8);
                Target::control(&mut s);
            }
            _ => {}
        }
        s.at = s.at.wrapping_add(1);
        Ack::Ack
    }

    fn read(&self) -> u8 {
        let s = self.state.lock();
        self.byte(&s, s.at)
    }

    fn read_ack(&self, _ack: Ack) {
        let mut s = self.state.lock();
        s.at = s.at.wrapping_add(1);
    }

    fn stop(&self) {
        self.state.lock().pointed = false;
    }
}

/// The device.
#[derive(Debug)]
pub struct Gauge {
    target: Arc<Target>,
    bus: Arc<I2cBus>,
}

impl Gauge {
    fn new(props: &Props) -> rsemu_core::Result<Gauge> {
        let mut r = props.reader();
        let bus = r.require_str("bus")?;
        let soc = r.or("soc", 80u64)?.min(100) as u16;
        let voltage_mv = r.or("voltage-mv", 3900u64)?.min(6000) as u16;
        let current_ma = r.or("current-ma", -60i64)?.clamp(-32768, 32767) as i16;
        let temperature_dk = r.or("temperature-dk", 2982u64)?.min(0xFFFF) as u16;
        let design_mah = r.or("design-mah", 1000u64)?.min(0xFFFF) as u16;
        r.finish()?;
        let bus = buses::attach(props, bus)?;
        Ok(Gauge {
            target: Arc::new(Target {
                battery: Battery {
                    soc,
                    voltage_mv,
                    current_ma,
                    temperature_dk,
                    design_mah,
                },
                state: Mutex::with_rank(
                    LockRank::DEVICE,
                    State {
                        at: 0,
                        pointed: false,
                        sub: 0,
                        answer: 0,
                        sealed: false,
                    },
                ),
            }),
            bus,
        })
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: 1,
    summary: "the Passport Batch 2's BQ27520-G4 fuel gauge at its standard commands (STOP-GAP for rsemu#277)",
    properties: &[
        PropertySpec {
            name: "bus",
            kind: ValueKind::Str,
            required: true,
            summary: "the I2C bus it sits on, by name",
        },
        PropertySpec {
            name: "soc",
            kind: ValueKind::Uint,
            required: false,
            summary: "StateOfCharge(), percent (default 80)",
        },
        PropertySpec {
            name: "voltage-mv",
            kind: ValueKind::Uint,
            required: false,
            summary: "Voltage(), mV (default 3900)",
        },
        PropertySpec {
            name: "current-ma",
            kind: ValueKind::Int,
            required: false,
            summary: "AverageCurrent(), mA, negative discharging (default -60)",
        },
        PropertySpec {
            name: "temperature-dk",
            kind: ValueKind::Uint,
            required: false,
            summary: "Temperature(), 0.1 K (default 2982, 25 C)",
        },
        PropertySpec {
            name: "design-mah",
            kind: ValueKind::Uint,
            required: false,
            summary: "DesignCapacity() and FullChargeCapacity(), mAh (default 1000)",
        },
    ],
    construct: |props| Ok(Box::new(Gauge::new(props)?)),
};

impl Device for Gauge {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        self.bus
            .attach(Arc::clone(&self.target) as Arc<dyn I2cSlave>)
    }

    fn reset(&self, kind: ResetKind) {
        let mut s = self.target.state.lock();
        s.at = 0;
        s.pointed = false;
        s.sub = 0;
        s.answer = 0;
        // The seal is in the gauge's data flash, kept with the cell in.
        if kind.is_power_on() {
            s.sealed = false;
        }
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        let s = self.target.state.lock();
        w.write_u32(u32::from(s.at) | (u32::from(s.pointed) << 8) | (u32::from(s.sealed) << 9))?;
        w.write_u32(u32::from(s.sub) | (u32::from(s.answer) << 16))
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let a = r.read_u32()?;
        let b = r.read_u32()?;
        let mut s = self.target.state.lock();
        s.at = a as u8;
        s.pointed = a & (1 << 8) != 0;
        s.sealed = a & (1 << 9) != 0;
        s.sub = b as u16;
        s.answer = (b >> 16) as u16;
        Ok(())
    }
}

impl Instance for Gauge {}

/// Add the class to a build: registry, validator and constructor.
pub fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut rsemu_core::machine::validate::ClassTable,
    bindings: &mut Bindings,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(
        ClassSchema::new(CLASS_NAME)
            .prop(PropSchema::new("bus", ValueKind::Str).required())
            .prop(PropSchema::new("soc", ValueKind::Uint).range(0, 100))
            .prop(PropSchema::new("voltage-mv", ValueKind::Uint).range(0, 6000))
            .prop(PropSchema::new("current-ma", ValueKind::Int))
            .prop(PropSchema::new("temperature-dk", ValueKind::Uint).range(0, 0xFFFF))
            .prop(PropSchema::new("design-mah", ValueKind::Uint).range(0, 0xFFFF)),
    );
    bindings.bind(CLASS_NAME, |props| Ok(Arc::new(Gauge::new(props)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> Target {
        Target {
            battery: Battery {
                soc: 80,
                voltage_mv: 3900,
                current_ma: -60,
                temperature_dk: 2982,
                design_mah: 1000,
            },
            state: Mutex::with_rank(
                LockRank::DEVICE,
                State {
                    at: 0,
                    pointed: false,
                    sub: 0,
                    answer: 0,
                    sealed: false,
                },
            ),
        }
    }

    /// `HAL_I2C_Mem_Read` of a 16-bit register: pointer, repeated START, two bytes.
    fn read16(t: &Target, cmd: u8) -> u16 {
        assert_eq!(
            t.address(Address::Seven(ADDRESS), Direction::Write),
            Ack::Ack
        );
        t.write(cmd);
        t.address(Address::Seven(ADDRESS), Direction::Read);
        let lo = t.read();
        t.read_ack(Ack::Ack);
        let hi = t.read();
        t.read_ack(Ack::Nack);
        t.stop();
        u16::from_le_bytes([lo, hi])
    }

    /// The firmware's `Control()`: 0x00 and 0x01 written apart, then read.
    fn control(t: &Target, sub: u16) -> u16 {
        for (reg, b) in [(0u8, sub as u8), (1, (sub >> 8) as u8)] {
            t.address(Address::Seven(ADDRESS), Direction::Write);
            t.write(reg);
            t.write(b);
            t.stop();
        }
        read16(t, 0x00)
    }

    #[test]
    fn answers_what_the_firmware_checks() {
        let t = target();
        assert_eq!(control(&t, DEVICE_TYPE), TYPE_BQ27520);
        assert_eq!(control(&t, CONTROL_STATUS) & SS, 0);
        control(&t, SEALED);
        assert_ne!(control(&t, CONTROL_STATUS) & SS, 0);
        assert_eq!(read16(&t, 0x08), 3900);
        assert_eq!(read16(&t, 0x20), 80);
        assert_ne!(read16(&t, 0x0A) & BAT_DET, 0);
        assert_eq!(read16(&t, 0x2E), 1000);
        assert_eq!(read16(&t, 0x10), 800);
        assert_eq!(read16(&t, 0x14), (-60i16) as u16);
    }

    #[test]
    fn other_addresses_are_not_answered() {
        let t = target();
        assert_eq!(t.address(Address::Seven(0x34), Direction::Write), Ack::Nack);
    }
}
