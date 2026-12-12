//! STOP-GAP (rsemu#251; docs/wallets/trezor.md, *Safe 7: the BLE
//! co-processor*): the STM32U5's SPI as a **slave**, which rsemu's
//! `stm32.spi-h7` configures but does not clock ("Slave mode ... clocks
//! nothing"). The Safe 7's SPI1 is the slave of its BLE part's SPIM0
//! (`super::ble`), so this class stands in for `spi1` until rsemu models it.
//!
//! The register map is RM0456 Rev 7 §68.8 (the U5's SPI, the H7's IP: `CR1`
//! `0x00`, `CR2` `0x04`, `CFG1` `0x08`, `CFG2` `0x0C`, `IER` `0x10`, `SR`
//! `0x14`, `IFCR` `0x18`, `TXDR` `0x20`, `RXDR` `0x30`), and only what a
//! slave with 8-bit frames needs (§68.4.10 – §68.4.14):
//!
//! * `SPE` (`CR1` bit 0) enables; clearing it empties both FIFOs and ends
//!   the transfer. `TSIZE` (`CR2`) frames make a transfer: `EOT` and `TXC`
//!   when they have all been received, `TXTF` when they have all been
//!   written to `TXDR`, `CTSIZE` (`SR` 31:16) the frames left.
//! * `RXP`, `TXP`, `DXP`, `RXPLVL` from the FIFOs (a packet is one frame:
//!   `FTHLV` is not modelled); `dma-rx` is high while `RXDMAEN` and a frame
//!   waits, `dma-tx` while `TXDMAEN`, `SPE`, room and `TXTF` clear; `irq`
//!   is the `IER`-enabled flags.
//! * A master's burst (`exchange`) takes one frame from the transmit FIFO
//!   per frame it clocks in (zero once it is empty, `UDR` not raised) and
//!   queues what it clocked in for the receive FIFO.
//!
//! **Where it departs from the part, and why.** The bridge between the two
//! machines delivers a master's whole burst at once, while this MCU's DMA
//! could only refill a 16-byte FIFO as its own machine runs. So the
//! transmit FIFO holds a whole transfer (`TSIZE` frames) rather than 16
//! bytes: the DMA fills it before the master clocks, and the master reads
//! what the firmware queued. The receive side keeps 16 frames and refills
//! from the burst as the DMA drains it. Not modelled: CRC, `UDR`, `MODF`,
//! `FTHLV`, frames other than 8 bits, the TI and I²S modes, `NSS` (each
//! burst is a selected transaction).

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind, SinkPin};
use rsemu_core::error::BusError;
use rsemu_core::machine::Bindings;
use rsemu_core::machine::realize::Instance;
use rsemu_core::machine::validate::{ClassSchema, ClassTable, PortDir, PropSchema};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::space::{AccessConstraints, MemAttrs, MemOps, MemResult, Region, RegionRef};
use rsemu_core::state::{ChunkReader, ChunkWriter, Sink, Source};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::value::{Endian, Width};
use rsemu_core::wire::{Level, WireId, WireSink, WireSource};

/// The class name a board file writes.
pub const CLASS_NAME: &str = "trezor.spi-slave";

const CR1: u64 = 0x00;
const CR2: u64 = 0x04;
const CFG1: u64 = 0x08;
const CFG2: u64 = 0x0c;
const IER: u64 = 0x10;
const SR: u64 = 0x14;
const IFCR: u64 = 0x18;
const TXDR: u64 = 0x20;
const RXDR: u64 = 0x30;
/// The block's aperture (RM0456 §68.8.13, up to `I2SCFGR`).
const REGISTER_BYTES: u64 = 0x54;

const SPE: u32 = 1;
const RXDMAEN: u32 = 1 << 14;
const TXDMAEN: u32 = 1 << 15;
/// `SR` bits.
const RXP: u32 = 1;
const TXP: u32 = 1 << 1;
const DXP: u32 = 1 << 2;
const EOT: u32 = 1 << 3;
const TXTF: u32 = 1 << 4;
const TXC: u32 = 1 << 12;
/// The flags `IFCR` clears (EOT, TXTF, UDR, OVR, CRCE, TIFRE, MODF, SUSP).
const IFCR_MASK: u32 = 0b1011_1111_1000;
/// The receive FIFO's depth on SPI1 (RM0456 §68.3, 16 bytes).
const RX_FIFO: usize = 16;

#[derive(Debug, Default)]
struct State {
    cr1: u32,
    cr2: u32,
    cfg1: u32,
    cfg2: u32,
    ier: u32,
    /// The sticky flags (`EOT`, `TXTF`, ...); the FIFO ones are computed.
    flags: u32,
    tx: VecDeque<u8>,
    rx: VecDeque<u8>,
    /// What a master clocked in, not yet in the receive FIFO.
    incoming: VecDeque<u8>,
    /// Frames of the current transfer written to `TXDR`, and received.
    written: u32,
    received: u32,
    /// Bursts a master clocked while the block was off, for a trace.
    missed: u64,
}

impl State {
    fn tsize(&self) -> u32 {
        self.cr2 & 0xffff
    }

    fn enabled(&self) -> bool {
        self.cr1 & SPE != 0
    }

    /// The transmit FIFO's room: a whole transfer (see the module).
    fn tx_room(&self) -> bool {
        let cap = (self.tsize() as usize).max(RX_FIFO);
        self.tx.len() < cap && (self.tsize() == 0 || self.written < self.tsize())
    }

    fn sr(&self) -> u32 {
        let mut sr = self.flags;
        if !self.rx.is_empty() {
            sr |= RXP;
        }
        if self.tx_room() && self.flags & TXTF == 0 {
            sr |= TXP;
        }
        if sr & (RXP | TXP) == RXP | TXP {
            sr |= DXP;
        }
        if self.tx.is_empty() {
            sr |= TXC;
        }
        let lvl = self.rx.len().min(3) as u32;
        sr |= lvl << 13;
        let left = self.tsize().saturating_sub(self.received);
        sr |= left << 16;
        sr
    }

    /// Move what a master clocked in into the receive FIFO, as far as it
    /// has room.
    fn fill(&mut self) {
        while self.rx.len() < RX_FIFO {
            let Some(b) = self.incoming.pop_front() else {
                break;
            };
            self.rx.push_back(b);
            self.received += 1;
            if self.tsize() != 0 && self.received == self.tsize() {
                self.flags |= EOT;
            }
        }
    }

    fn lines(&self) -> (bool, bool, bool) {
        let sr = self.sr();
        let irq = self.ier & sr & 0x3ff != 0;
        let rx = self.cfg1 & RXDMAEN != 0 && !self.rx.is_empty();
        let tx =
            self.cfg1 & TXDMAEN != 0 && self.enabled() && self.tx_room() && self.flags & TXTF == 0;
        (irq, rx, tx)
    }

    fn stop(&mut self) {
        self.tx.clear();
        self.rx.clear();
        self.incoming.clear();
        self.written = 0;
        self.received = 0;
    }
}

/// The block.
pub struct SpiSlave {
    state: Mutex<State>,
    region: RegionRef,
    /// `irq`, `dma-rx`, `dma-tx`, and the levels last driven on them.
    outs: Mutex<[Option<WireSource>; 3]>,
    driven: Mutex<[Option<bool>; 3]>,
    me: Mutex<Option<alloc::sync::Weak<SpiSlave>>>,
}

impl fmt::Debug for SpiSlave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpiSlave").finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Regs(alloc::sync::Weak<SpiSlave>);

impl MemOps for Regs {
    fn read(&self, offset: u64, dst: &mut [u8], attrs: MemAttrs) -> MemResult {
        let Some(dev) = self.0.upgrade() else {
            dst.fill(0);
            return Ok(());
        };
        let register = offset & !3;
        let at = (offset & 3) as usize;
        if register == RXDR {
            let mut s = dev.state.lock();
            for b in dst.iter_mut() {
                *b = if attrs.debug {
                    s.rx.front().copied().unwrap_or(0)
                } else {
                    s.rx.pop_front().unwrap_or(0)
                };
            }
            if !attrs.debug {
                s.fill();
                drop(s);
                dev.settle();
            }
            return Ok(());
        }
        let s = dev.state.lock();
        let v = match register {
            CR1 => s.cr1,
            CR2 => s.cr2,
            CFG1 => s.cfg1,
            CFG2 => s.cfg2,
            IER => s.ier,
            SR => s.sr(),
            _ => 0,
        };
        let bytes = v.to_le_bytes();
        let n = dst.len().min(4 - at);
        dst[..n].copy_from_slice(&bytes[at..at + n]);
        Ok(())
    }

    fn write(&self, offset: u64, src: &[u8], attrs: MemAttrs) -> MemResult {
        if attrs.debug {
            return Err(BusError::BadAccess);
        }
        let Some(dev) = self.0.upgrade() else {
            return Ok(());
        };
        let register = offset & !3;
        let at = (offset & 3) as usize;
        {
            let mut s = dev.state.lock();
            if register == TXDR {
                for &b in src {
                    if s.tx_room() && s.flags & TXTF == 0 {
                        s.tx.push_back(b);
                        s.written += 1;
                        if s.tsize() != 0 && s.written == s.tsize() {
                            s.flags |= TXTF;
                        }
                    }
                }
            } else {
                let old = match register {
                    CR1 => s.cr1,
                    CR2 => s.cr2,
                    CFG1 => s.cfg1,
                    CFG2 => s.cfg2,
                    IER => s.ier,
                    _ => 0,
                };
                let mut bytes = old.to_le_bytes();
                let n = src.len().min(4 - at);
                bytes[at..at + n].copy_from_slice(&src[..n]);
                let v = u32::from_le_bytes(bytes);
                match register {
                    CR1 => {
                        let was = s.enabled();
                        s.cr1 = v;
                        if was && !s.enabled() {
                            s.stop();
                        } else if !was && s.enabled() {
                            s.stop();
                            s.flags &= !(EOT | TXTF);
                        }
                    }
                    CR2 => s.cr2 = v,
                    CFG1 => s.cfg1 = v,
                    CFG2 => s.cfg2 = v,
                    IER => s.ier = v,
                    IFCR => s.flags &= !(v & IFCR_MASK),
                    _ => {}
                }
            }
        }
        dev.settle();
        Ok(())
    }

    fn constraints(&self) -> AccessConstraints {
        AccessConstraints::ANY
            .with_widths(Width::U8, Width::U32)
            .with_endian(Endian::Little)
    }
}

/// `enable` / `reset` from RCC: a reset puts the registers back.
struct Gate(alloc::sync::Weak<SpiSlave>);

impl fmt::Debug for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SpiSlaveGate")
    }
}

impl WireSink for Gate {
    fn set_level(&self, _src: WireId, line: u32, level: Level) {
        if line == 1
            && level.is_high()
            && let Some(dev) = self.0.upgrade()
        {
            *dev.state.lock() = State::default();
            dev.settle();
        }
    }
}

impl SpiSlave {
    fn new(props: &Props) -> rsemu_core::Result<Arc<SpiSlave>> {
        let mut r = props.reader();
        // Accepted for the MCU file's `spi1` statement's sake; unused.
        let _ = r.optional_str("variant")?;
        let _ = r.optional_str("link")?;
        let _ = r.optional_str("bus")?;
        let _: u64 = r.or("fifo", 16u64)?;
        r.finish()?;
        Ok(Arc::new_cyclic(|me: &alloc::sync::Weak<SpiSlave>| {
            SpiSlave {
                state: Mutex::with_rank(LockRank::DEVICE, State::default()),
                region: Arc::new(Region::io(
                    "trezor-spi-slave",
                    REGISTER_BYTES,
                    Arc::new(Regs(me.clone())) as Arc<dyn MemOps>,
                )),
                outs: Mutex::with_rank(LockRank::DEVICE, [None, None, None]),
                driven: Mutex::with_rank(LockRank::LEAF, [None; 3]),
                me: Mutex::with_rank(LockRank::LEAF, Some(me.clone())),
            }
        }))
    }

    /// Drive `irq`, `dma-rx` and `dma-tx` where they moved.
    pub fn settle(&self) {
        let (irq, rx, tx) = self.state.lock().lines();
        let want = [irq, rx, tx];
        let outs = self.outs.lock();
        for (i, w) in want.into_iter().enumerate() {
            let moved = {
                let mut d = self.driven.lock();
                let m = d[i] != Some(w);
                d[i] = Some(w);
                m
            };
            if moved && let Some(src) = &outs[i] {
                src.set(Level::from_bool(w));
            }
        }
    }

    /// One frame of a master's burst: what it clocks in, and what this slave
    /// shifts out. Call [`SpiSlave::settle`] once the burst is over (the
    /// master runs on another machine; the request lines move on this one's
    /// side).
    pub fn exchange(&self, mosi: u8) -> u8 {
        let mut s = self.state.lock();
        if !s.enabled() {
            s.missed += 1;
            return 0;
        }
        s.incoming.push_back(mosi);
        s.tx.pop_front().unwrap_or(0)
    }

    /// The end of a master's burst: what it clocked in reaches the receive
    /// FIFO, and the request lines move.
    pub fn end_burst(&self) {
        self.state.lock().fill();
        self.settle();
    }

    /// For the trace: whether enabled, the frames left, what a master
    /// clocked while it was off.
    pub fn describe(&self) -> String {
        let s = self.state.lock();
        alloc::format!(
            "spe={} tsize={} rx={} in={} tx={} missed={}",
            u8::from(s.enabled()),
            s.tsize(),
            s.rx.len(),
            s.incoming.len(),
            s.tx.len(),
            s.missed
        )
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: 1,
    summary: "STOP-GAP: the STM32U5 SPI as a slave (rsemu's stm32.spi-h7 does not clock one)",
    properties: &[
        PropertySpec {
            name: "variant",
            kind: ValueKind::Str,
            required: false,
            summary: "accepted and unused (the U5's register map)",
        },
        PropertySpec {
            name: "fifo",
            kind: ValueKind::Uint,
            required: false,
            summary: "accepted and unused (SPI1's 16 bytes)",
        },
        PropertySpec {
            name: "link",
            kind: ValueKind::Str,
            required: false,
            summary: "accepted and unused",
        },
        PropertySpec {
            name: "bus",
            kind: ValueKind::Str,
            required: false,
            summary: "accepted and unused",
        },
    ],
    construct: |props| {
        let dev = SpiSlave::new(props)?;
        Ok(Box::new(Shell(dev)))
    },
};

/// The device as the registry's constructor hands it out (the bindings
/// below hand out the `Arc` itself).
#[derive(Debug)]
struct Shell(Arc<SpiSlave>);

impl Device for SpiSlave {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, _kind: ResetKind) {
        *self.state.lock() = State::default();
        *self.driven.lock() = [None; 3];
    }

    fn region(&self, name: &str) -> Option<RegionRef> {
        matches!(name, "" | "regs").then(|| Arc::clone(&self.region))
    }

    fn sink(&self, port: &str, _sources: &[WireId]) -> Option<SinkPin> {
        let line = match port {
            "enable" => 0,
            "reset" => 1,
            _ => return None,
        };
        let me = self.me.lock().clone()?;
        Some(SinkPin {
            sink: Arc::new(Gate(me)),
            line,
        })
    }

    fn connect(&self, port: &str, source: WireSource) -> rsemu_core::Result<()> {
        let i = match port {
            "irq" => 0,
            "dma-rx" => 1,
            "dma-tx" => 2,
            _ => {
                return Err(rsemu_core::Error::Config {
                    at: port.to_string(),
                    message: "trezor.spi-slave drives irq, dma-rx and dma-tx".to_string(),
                });
            }
        };
        self.outs.lock()[i] = Some(source);
        Ok(())
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        let s = self.state.lock();
        for v in [
            s.cr1, s.cr2, s.cfg1, s.cfg2, s.ier, s.flags, s.written, s.received,
        ] {
            w.write_u32(v)?;
        }
        for q in [&s.tx, &s.rx, &s.incoming] {
            let b: Vec<u8> = q.iter().copied().collect();
            w.write_bytes(&b)?;
        }
        w.write_u64(s.missed)
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let mut s = State {
            cr1: r.read_u32()?,
            cr2: r.read_u32()?,
            cfg1: r.read_u32()?,
            cfg2: r.read_u32()?,
            ier: r.read_u32()?,
            flags: r.read_u32()?,
            written: r.read_u32()?,
            received: r.read_u32()?,
            ..State::default()
        };
        s.tx = r.read_bytes()?.iter().copied().collect();
        s.rx = r.read_bytes()?.iter().copied().collect();
        s.incoming = r.read_bytes()?.iter().copied().collect();
        s.missed = r.read_u64()?;
        *self.state.lock() = s;
        *self.driven.lock() = [None; 3];
        Ok(())
    }

    fn after_load(&self) {
        self.settle();
    }
}

impl Device for Shell {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }
    fn realize(&self, ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        self.0.realize(ctx)
    }
    fn reset(&self, kind: ResetKind) {
        self.0.reset(kind);
    }
    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        self.0.save(w)
    }
    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        self.0.load(r)
    }
}

impl Instance for SpiSlave {}

/// Add the class to a build. `keep` sees every instance constructed.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
    keep: impl Fn(&Arc<SpiSlave>) + Send + Sync + 'static,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(
        ClassSchema::new(CLASS_NAME)
            .prop(PropSchema::new("variant", ValueKind::Str))
            .prop(PropSchema::new("fifo", ValueKind::Uint))
            .prop(PropSchema::new("link", ValueKind::Str))
            .prop(PropSchema::new("bus", ValueKind::Str))
            .port("enable", PortDir::In)
            .port("reset", PortDir::In)
            .port("irq", PortDir::Out)
            .port("dma-rx", PortDir::Out)
            .port("dma-tx", PortDir::Out),
    );
    bindings.bind(CLASS_NAME, move |props| {
        let dev = SpiSlave::new(props)?;
        keep(&dev);
        Ok(dev)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Arc<SpiSlave> {
        let props = Props::new();
        SpiSlave::new(&props).unwrap()
    }

    fn w(d: &Arc<SpiSlave>, reg: u64, v: u32) {
        Regs(Arc::downgrade(d))
            .write(reg, &v.to_le_bytes(), MemAttrs::default())
            .unwrap();
    }

    fn r(d: &Arc<SpiSlave>, reg: u64) -> u32 {
        let mut b = [0u8; 4];
        Regs(Arc::downgrade(d))
            .read(reg, &mut b, MemAttrs::default())
            .unwrap();
        u32::from_le_bytes(b)
    }

    fn rb(d: &Arc<SpiSlave>, reg: u64) -> u8 {
        let mut b = [0u8; 1];
        Regs(Arc::downgrade(d))
            .read(reg, &mut b, MemAttrs::default())
            .unwrap();
        b[0]
    }

    #[test]
    fn a_burst_reaches_the_receive_fifo_and_ends_the_transfer() {
        let d = block();
        w(&d, CR2, 20);
        w(&d, CR1, SPE);
        // The firmware queues its answer, as its DMA would.
        for b in 0..20u8 {
            Regs(Arc::downgrade(&d))
                .write(TXDR, &[b + 100], MemAttrs::default())
                .unwrap();
        }
        assert_ne!(r(&d, SR) & TXTF, 0);
        let miso: Vec<u8> = (0..20u8).map(|b| d.exchange(b)).collect();
        assert_eq!(miso, (100..120u8).collect::<Vec<_>>());
        d.end_burst();
        assert_eq!(r(&d, SR) >> 13 & 3, 3);
        // Byte reads, as the DMA makes them: a word read takes four frames.
        let got: Vec<u8> = (0..20).map(|_| rb(&d, RXDR)).collect();
        assert_eq!(got, (0..20u8).collect::<Vec<_>>());
        assert_ne!(r(&d, SR) & EOT, 0);
        assert_eq!(r(&d, SR) >> 16, 0);
        w(&d, IFCR, EOT);
        assert_eq!(r(&d, SR) & EOT, 0);
    }

    #[test]
    fn a_disabled_block_misses_the_burst() {
        let d = block();
        assert_eq!(d.exchange(7), 0);
        d.end_burst();
        assert_eq!(r(&d, SR) & RXP, 0);
    }
}
