//! A tap on the OPTIGA's I²C bus, between the MCU and rsemu's
//! `infineon.optiga`.
//!
//! The part is moved to a bus of its own that no controller masters
//! ([`INNER_BUS`]); the tap takes its place on the MCU's bus and forwards
//! every call to the part's [`I2cSlave`] face. It adds no time and changes
//! nothing: it is a bring-up trace. `WLTEMU_OPTIGA=1` prints every transfer,
//! both ways, as it happens. Frames are the IFX I2C data link's (FCTR, LEN,
//! packet, FCS; IFX I2C Protocol Specification §3); under the Shielded
//! Connection their payload is encrypted.
//!
//! (Until rsemu 0.0.28 it also re-framed the HMAC verification the Safe
//! 5 and Safe 3 authorize with, the stop-gap for rsemu#155.)

use alloc::sync::Arc;
use alloc::vec::Vec;

use rsemu_bus::i2c::{Ack, Address, Direction, I2cSlave};
use rsemu_core::Captured;
use rsemu_core::sync::{LockRank, Mutex};

/// The bus the part is moved to.
pub const INNER_BUS: &str = "wltemu-optiga-tap";
/// The bus the touch controller is moved to under `WLTEMU_TOUCH_I2C=1`
/// (the same tap, on the touch panel's bus: a bring-up trace).
pub const TOUCH_BUS: &str = "wltemu-touch-tap";

#[derive(Debug, Default)]
struct State {
    /// The direction of the transfer in progress, if one is.
    dir: Option<Direction>,
    /// Its bytes so far (for the trace).
    bytes: Vec<u8>,
    /// The byte the part last put on the bus, delivered at its acknowledge.
    out: u8,
}

/// The tap. See the module documentation.
#[derive(Debug)]
pub struct OptigaTap {
    part: Arc<Captured<dyn I2cSlave>>,
    print: bool,
    /// What the trace calls the part.
    label: &'static str,
    state: Mutex<State>,
}

impl OptigaTap {
    pub fn new(part: Arc<Captured<dyn I2cSlave>>, print: bool) -> OptigaTap {
        OptigaTap::labelled(part, print, "optiga")
    }

    /// A tap whose trace names the part `label`.
    pub fn labelled(
        part: Arc<Captured<dyn I2cSlave>>,
        print: bool,
        label: &'static str,
    ) -> OptigaTap {
        OptigaTap {
            part,
            print,
            label,
            state: Mutex::with_rank(LockRank::LEAF, State::default()),
        }
    }

    /// The end of a transfer: print it.
    fn finish(&self) {
        let (dir, bytes) = {
            let mut s = self.state.lock();
            (s.dir.take(), core::mem::take(&mut s.bytes))
        };
        if let (true, Some(dir)) = (self.print, dir) {
            print(self.label, dir, &bytes);
        }
    }
}

#[cfg(feature = "std")]
fn print(label: &str, dir: Direction, bytes: &[u8]) {
    use core::fmt::Write;
    let mut s = alloc::string::String::new();
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    let arrow = match dir {
        Direction::Write => "->",
        Direction::Read => "<-",
    };
    std::eprintln!("{label} {arrow} {s}");
}

#[cfg(not(feature = "std"))]
fn print(_label: &str, _dir: Direction, _bytes: &[u8]) {}

impl I2cSlave for OptigaTap {
    fn address(&self, address: Address, dir: Direction) -> Ack {
        let Some(part) = self.part.last() else {
            return Ack::Nack;
        };
        // A repeated START ends the transfer before it.
        if self.state.lock().dir.is_some() {
            self.finish();
        }
        let ack = part.address(address, dir);
        if ack == Ack::Ack {
            self.state.lock().dir = Some(dir);
        }
        ack
    }

    fn write(&self, byte: u8) -> Ack {
        self.state.lock().bytes.push(byte);
        self.part.last().map_or(Ack::Nack, |p| p.write(byte))
    }

    fn read(&self) -> u8 {
        let b = self.part.last().map_or(0xff, |p| p.read());
        self.state.lock().out = b;
        b
    }

    fn read_ack(&self, ack: Ack) {
        {
            let mut s = self.state.lock();
            let b = s.out;
            s.bytes.push(b);
        }
        if let Some(p) = self.part.last() {
            p.read_ack(ack);
        }
    }

    fn stop(&self) {
        if let Some(p) = self.part.last() {
            self.finish();
            p.stop();
        }
    }

    fn stretching(&self) -> bool {
        self.part.last().is_some_and(|p| p.stretching())
    }

    fn peek(&self) -> u8 {
        self.part.last().map_or(0xff, |p| p.peek())
    }
}

/// A bring-up tap on an SPI chip select (`WLTEMU_SPI=<bus>`): forwards every
/// word to the part it replaces and prints each selected burst (chip select
/// down to up) as hex on stderr, with the part's own words in brackets when
/// it answers anything but zero. Commands and display data travel the same
/// way, so a 128-byte burst on an OLED is a page of pixels and the short
/// ones between are commands. Native builds only; it adds no time.
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct SpiLog {
    pub name: alloc::string::String,
    pub part: Arc<dyn rsemu_bus::spi::SpiSlave>,
    /// The burst so far: each word out and the part's answer.
    pub burst: Mutex<Vec<(u8, u8)>>,
}

#[cfg(feature = "std")]
impl rsemu_bus::spi::SpiSlave for SpiLog {
    fn format(&self) -> rsemu_bus::spi::Format {
        self.part.format()
    }

    fn select(&self, selected: bool) {
        if !selected {
            let b = core::mem::take(&mut *self.burst.lock());
            if !b.is_empty() {
                let hex: alloc::string::String =
                    b.iter().map(|x| alloc::format!("{:02x}", x.0)).collect();
                let mut line = alloc::format!("spi {} [{}] {hex}", self.name, b.len());
                if b.iter().any(|x| x.1 != 0) {
                    let back: alloc::string::String =
                        b.iter().map(|x| alloc::format!("{:02x}", x.1)).collect();
                    line += &alloc::format!(" [{back}]");
                }
                std::eprintln!("{line}");
            }
        }
        self.part.select(selected);
    }

    fn transfer(&self, mosi: u32) -> u32 {
        let miso = self.part.transfer(mosi);
        self.burst.lock().push((mosi as u8, miso as u8));
        miso
    }

    fn peek(&self) -> u32 {
        self.part.peek()
    }
}

/// A bring-up probe on an I²C bus (`WLTEMU_I2C=<bus>[:<hex>],...`):
/// attached beside the parts, it prints every address the controller
/// offers, with its direction, as `i2c <bus> Seven(107) W`. Probes no part
/// acknowledges are what the firmware looks for and does not find. With
/// `:<hex>` it also answers that address itself, as a part that takes every
/// byte and reads zero, and prints each transfer's bytes: what the firmware
/// says to a part that is not modelled. Native builds only; it adds no time.
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct I2cProbes {
    name: alloc::string::String,
    answer: Option<u8>,
    /// The transfer it answers: its direction and bytes so far.
    open: Mutex<Option<(Direction, Vec<u8>)>>,
}

#[cfg(feature = "std")]
impl I2cProbes {
    pub fn new(name: &str, answer: Option<u8>) -> I2cProbes {
        I2cProbes {
            name: alloc::string::String::from(name),
            answer,
            open: Mutex::with_rank(LockRank::LEAF, None),
        }
    }

    fn finish(&self) {
        let open = self.open.lock().take();
        if let Some((dir, bytes)) = open {
            print(&self.name, dir, &bytes);
        }
    }
}

#[cfg(feature = "std")]
impl I2cSlave for I2cProbes {
    fn address(&self, address: Address, dir: Direction) -> Ack {
        self.finish();
        let d = match dir {
            Direction::Write => 'W',
            Direction::Read => 'R',
        };
        std::eprintln!("i2c {} {address:?} {d}", self.name);
        if self.answer.is_some_and(|a| address == Address::Seven(a)) {
            *self.open.lock() = Some((dir, Vec::new()));
            Ack::Ack
        } else {
            Ack::Nack
        }
    }

    fn write(&self, byte: u8) -> Ack {
        match &mut *self.open.lock() {
            Some((_, bytes)) => {
                bytes.push(byte);
                Ack::Ack
            }
            None => Ack::Nack,
        }
    }

    fn read(&self) -> u8 {
        0
    }

    fn read_ack(&self, _ack: Ack) {
        if let Some((_, bytes)) = &mut *self.open.lock() {
            bytes.push(0);
        }
    }

    fn stop(&self) {
        self.finish();
    }

    fn stretching(&self) -> bool {
        false
    }

    fn peek(&self) -> u8 {
        0
    }
}

/// A bring-up trace on a DSI link (`WLTEMU_DSI=1`): rsemu's
/// `orise.otm8009a`, when a board file names one as its DSI panel, built
/// inside a wrapper that prints every packet the host sends it and the
/// answer, as `dsi dt=39 <bytes> -> <answer>`. The init sequence a firmware
/// sends tells its panel's controller apart (the manufacturer commands, the
/// ID registers it reads). Native builds only; it adds no time.
#[cfg(feature = "std")]
pub struct DsiLog {
    panel: rsemu_dev_display::dsipanel::DsiPanel,
    inner: Arc<dyn rsemu_bus::dsi::DsiPeripheral>,
    me: Mutex<alloc::sync::Weak<DsiLog>>,
}

#[cfg(feature = "std")]
impl core::fmt::Debug for DsiLog {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("DsiLog")
    }
}

#[cfg(feature = "std")]
impl DsiLog {
    pub fn new(props: &rsemu_core::props::Props) -> rsemu_core::error::Result<Arc<DsiLog>> {
        let panel = rsemu_dev_display::dsipanel::DsiPanel::new(
            rsemu_dev_display::dsipanel::Variant::Otm8009a,
            props,
        )?;
        let inner = panel.peripheral();
        let log = Arc::new(DsiLog {
            panel,
            inner,
            me: Mutex::with_rank(LockRank::LEAF, alloc::sync::Weak::new()),
        });
        *log.me.lock() = Arc::downgrade(&log);
        Ok(log)
    }

    /// The panel class's constructor: the wrapper, and the picture of the
    /// panel inside it.
    pub fn built(
        props: &rsemu_core::props::Props,
    ) -> rsemu_core::error::Result<rsemu_dev_display::lcd::panel::Built> {
        let log = DsiLog::new(props)?;
        let panel = log.panel.panel();
        Ok(rsemu_dev_display::lcd::panel::Built {
            instance: log,
            panel,
        })
    }
}

#[cfg(feature = "std")]
impl rsemu_bus::dsi::DsiPeripheral for DsiLog {
    fn packet(&self, packet: &rsemu_bus::dsi::Packet) -> rsemu_bus::dsi::Response {
        let answer = self.inner.packet(packet);
        let hex: alloc::string::String = packet
            .data
            .iter()
            .map(|b| alloc::format!("{b:02x}"))
            .collect();
        std::eprintln!("dsi dt={:02x} {hex} -> {answer:?}", packet.dt.0);
        answer
    }

    fn video(&self, feed: Option<rsemu_bus::dsi::VideoFeed>) {
        std::eprintln!("dsi video {}", feed.is_some());
        self.inner.video(feed);
    }

    fn tearing_effect(&self) -> bool {
        self.inner.tearing_effect()
    }
}

#[cfg(feature = "std")]
impl rsemu_core::device::Device for DsiLog {
    fn class(&self) -> &'static rsemu_core::device::DeviceClass {
        self.panel.class()
    }

    fn realize(
        &self,
        ctx: &mut rsemu_core::device::RealizeCtx<'_>,
    ) -> rsemu_core::error::Result<()> {
        self.panel.realize(ctx)
    }

    fn reset(&self, kind: rsemu_core::device::ResetKind) {
        self.panel.reset(kind);
    }

    fn save(&self, w: &mut rsemu_core::state::ChunkWriter<'_>) -> rsemu_core::error::Result<()> {
        self.panel.save(w)
    }

    fn load(&self, r: &mut rsemu_core::state::ChunkReader<'_>) -> rsemu_core::error::Result<()> {
        self.panel.load(r)
    }

    fn export(&self, which: rsemu_core::device::ExportId) -> Option<rsemu_core::device::Export> {
        if which != rsemu_core::device::ExportId::DSI_PERIPHERAL {
            return self.panel.export(which);
        }
        let me: Arc<dyn rsemu_bus::dsi::DsiPeripheral> = self.me.lock().upgrade()?;
        Some(rsemu_core::device::Export::Opaque(
            Arc::new(rsemu_bus::dsi::DsiPort(me)) as Arc<dyn core::any::Any + Send + Sync>,
        ))
    }
}

#[cfg(feature = "std")]
impl rsemu_core::machine::realize::Instance for DsiLog {}
