//! What every Trezor board shares: an rsemu MCU machine composed with our
//! wiring (`crate::board`), its Cortex-M core kept for diagnostics, the panel
//! captured into an RGBA surface, the touch port opened when the board has
//! one, and the entropy meters read by device path.
//!
//! The model-specific parts (which MCU, which wiring, what goes into flash,
//! how the firmware is entered) stay in the per-model modules.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::emu::capture;
use rsemu_bus::i2c::{I2cSlave, buses as i2c_buses};
use rsemu_core::Captured;
use rsemu_core::clock::GlobalTime;
use rsemu_core::entropy::EntropyMeter;
use rsemu_core::host::display::{PixelFormat, Scanout, Surface};
use rsemu_core::machine::{BuildOptions, Machine};
use rsemu_cpu_arm::v7m::ArmV7m;
use rsemu_dev_display::lcd::panel_display::PanelScanout;
use rsemu_dev_periph::ft6x06::{Panel, touch};
use rsemu_dev_periph::keypad::{DEFAULT_KEYPAD_PORT, Keys, keys};
use rsemu_dev_secure::infineon::optiga::Optiga;

use super::tap;
use crate::board::Edit;
use crate::wallet::usb::{FRAME_NS, UsbHost};
use crate::wallet::{EntropyCount, Frame};
use crate::{Error, Result};

/// How to build one board.
pub(crate) struct Spec<'a> {
    /// The board's name (the catalog id).
    pub name: &'a str,
    /// rsemu's MCU machine, by catalog name.
    pub mcu: &'a str,
    /// Changes inside the MCU's own statements.
    pub edits: &'a [Edit],
    /// Our wiring, `machines/<board>.board`.
    pub fragment: &'a str,
    /// Media the machine file names (`firmware`, ...), with their bytes.
    pub media: Vec<(&'a str, Vec<u8>)>,
    /// Device paths of the TRNGs, in [`crate::catalog::Model::entropy_sources`] order.
    pub entropy: &'a [&'a str],
    /// The FT6x06 touch port the fragment names, if the board has one.
    pub touch: Option<&'a str>,
    /// The USB bus the fragment's OTG controller names, if a host should sit
    /// on its other end ([`super::usb`]).
    pub usb: Option<&'a str>,
    /// The machine seed (rsemu's `seed` parameter of the MCU file: the
    /// TRNG's stream and the UID derive from it); `None` keeps the default.
    pub seed: Option<u64>,
    /// Which engine the board's Cortex-M cores run on ([`crate::wallet::Engine`]).
    pub engine: crate::wallet::Engine,
    /// The I²C bus the fragment's OPTIGA (`object optiga`) sits on: the part
    /// is reached through [`super::tap`] (its trace, `WLTEMU_OPTIGA=1`).
    pub optiga: Option<&'a str>,
    /// Whether the fragment has a `keypad.matrix` on the default port.
    pub buttons: bool,
}

/// A built board.
pub(crate) struct Board {
    pub machine: Machine,
    pub cpu: Arc<ArmV7m>,
    panel: PanelScanout,
    surface: Surface,
    seen: u64,
    generation: u64,
    meters: Vec<Option<Arc<EntropyMeter>>>,
    touch: Option<Arc<Panel>>,
    keys: Option<Arc<Keys>>,
    usb: Option<UsbHost>,
    /// The OPTIGA, when the board taps its bus. Its reset pin is a `wire`
    /// to `optiga.rst` in the board file; the diagnostics say when the part
    /// is held in reset.
    optiga: Option<Arc<Optiga>>,
    /// The Safe 7's BLE co-processor stand-in, when the fragment has one
    /// (`super::ble`); `WLTEMU_BLE=1` adds its trace to the diagnostics.
    ble: Option<Arc<super::ble::Ble>>,
    /// The application on the BLE part's own machine, stepped beside this
    /// one every [`super::ble::QUANTUM_NS`] (the Safe 7).
    radio: Option<super::ble::Radio>,
    /// The stop-gap SPI slave the fragment puts in place of an SPI, if any
    /// (`super::spi_slave`).
    spi_slave: Option<Arc<super::spi_slave::SpiSlave>>,
    /// `WLTEMU_UART=<port>`: a character port whose output is printed as
    /// it comes (a bring-up trace of a link to a part not modelled).
    #[cfg(feature = "std")]
    uart_log: Option<(String, Arc<rsemu_core::host::chardev::CharPort>)>,
}

impl core::fmt::Debug for Board {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Board")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

pub(crate) fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

impl Board {
    pub fn build(spec: Spec<'_>) -> Result<Board> {
        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(spec.mcu).ok_or(Error::Unimplemented(
            "the MCU machine is not compiled into rsemu",
        ))?;
        let tapped = spec.optiga;
        #[cfg(feature = "std")]
        let print = std::env::var_os("WLTEMU_OPTIGA").is_some();
        #[cfg(not(feature = "std"))]
        let print = false;
        let fragment = match tapped {
            Some(bus) => spec.fragment.replace(
                &alloc::format!("\"infineon.optiga\" {{ bus = \"{bus}\""),
                &alloc::format!("\"infineon.optiga\" {{ bus = \"{}\"", tap::INNER_BUS),
            ),
            None => String::from(spec.fragment),
        };
        // WLTEMU_TOUCH_I2C=1: the touch controller moves to a bus of its
        // own and a tap on its bus prints every transfer (a bring-up trace).
        #[cfg(feature = "std")]
        let touch_tap = std::env::var_os("WLTEMU_TOUCH_I2C")
            .and(spec.touch)
            .and_then(|_| {
                let at = fragment.find("\"focaltech.ft6x06\"")?;
                let key = "bus      = \"";
                let b = at + fragment[at..].find(key)? + key.len();
                let e = b + fragment[b..].find('"')?;
                Some((b, e, String::from(&fragment[b..e])))
            });
        #[cfg(not(feature = "std"))]
        let touch_tap: Option<(usize, usize, String)> = None;
        let mut fragment = fragment;
        if let Some((b, e, _)) = &touch_tap {
            fragment.replace_range(*b..*e, tap::TOUCH_BUS);
        }
        let source = crate::board::compose_with(entry.source, spec.edits, spec.name, &fragment)?;

        let engine = spec.engine;
        let cores: Arc<Captured<ArmV7m>> = Arc::new(Captured::new());
        let kept = Arc::clone(&cores);
        let mut registry = cat.registry().clone();
        let mut bindings = cat.bindings().clone();
        let mut classes = cat.classes().clone();
        let bles: Arc<Captured<super::ble::Ble>> = Arc::new(Captured::new());
        let kept_ble = Arc::clone(&bles);
        super::ble::install(&mut registry, &mut classes, &mut bindings, move |d| {
            kept_ble.push(d);
        })
        .map_err(rs)?;
        let slaves: Arc<Captured<super::spi_slave::SpiSlave>> = Arc::new(Captured::new());
        let kept_slave = Arc::clone(&slaves);
        super::spi_slave::install(&mut registry, &mut classes, &mut bindings, move |d| {
            kept_slave.push(d);
        })
        .map_err(rs)?;
        bindings.replace("cpu.arm.v7m", move |props| {
            let cpu = Arc::new(crate::board::cortex_m(props, engine)?);
            kept.push(&cpu);
            Ok(cpu)
        });
        let optiga: Arc<Captured<dyn I2cSlave>> = Arc::new(Captured::new());
        let part: Arc<Captured<Optiga>> = Arc::new(Captured::new());
        if tapped.is_some() {
            let kept = Arc::clone(&optiga);
            let kept_part = Arc::clone(&part);
            bindings.replace("infineon.optiga", move |props| {
                let p = Arc::new(Optiga::new(props)?);
                kept.push(&p.slave());
                kept_part.push(&p);
                Ok(p)
            });
        }
        let mut options = BuildOptions::new()
            .with_classes(classes)
            .with_bindings(bindings)
            .with_includes(cat.includes());
        if let Some(s) = spec.seed {
            options
                .resolve
                .params
                .push((alloc::string::String::from("seed"), alloc::format!("{s}")));
        }
        for (name, bytes) in spec.media {
            options.realize.media.insert(name, bytes);
        }
        // WLTEMU_DSI=1: an `orise.otm8009a` a board file names as its DSI
        // panel prints every packet it is sent (a bring-up trace).
        #[cfg_attr(not(feature = "std"), allow(unused_mut))]
        let mut classes = capture::classes();
        #[cfg(feature = "std")]
        if std::env::var_os("WLTEMU_DSI").is_some() {
            for c in classes.iter_mut().filter(|c| c.name == "orise.otm8009a") {
                c.construct = tap::DsiLog::built;
            }
        }
        capture::install_classes(&mut options, &classes).map_err(rs)?;
        if let Some(bus) = tapped {
            i2c_buses::open(&options.realize.hosts, bus)
                .and_then(|b| b.attach(Arc::new(tap::OptigaTap::new(Arc::clone(&optiga), print))))
                .map_err(rs)?;
        }
        let usb = match spec.usb {
            Some(name) => Some(UsbHost::new(
                rsemu_bus::usb::buses::open(&options.realize.hosts, name, 1).map_err(rs)?,
            )),
            None => None,
        };
        let keys = if spec.buttons {
            Some(keys::open(&options.realize.hosts, DEFAULT_KEYPAD_PORT).map_err(rs)?)
        } else {
            None
        };
        let touch = match spec.touch {
            Some(port) => Some(touch::open(&options.realize.hosts, port).map_err(rs)?),
            None => None,
        };
        if let (Some((_, _, bus)), Some(panel)) = (&touch_tap, &touch) {
            let part: Arc<Captured<dyn I2cSlave>> = Arc::new(Captured::new());
            let slave: Arc<dyn I2cSlave> = panel.clone();
            part.push(&slave);
            i2c_buses::open(&options.realize.hosts, bus)
                .and_then(|b| b.attach(Arc::new(tap::OptigaTap::labelled(part, true, "touch"))))
                .map_err(rs)?;
        }

        #[cfg(feature = "std")]
        let uart_log = match std::env::var("WLTEMU_UART") {
            Ok(name) => Some((
                name.clone(),
                rsemu_core::host::chardev::ports::open(&options.realize.hosts, &name)
                    .map_err(rs)?,
            )),
            Err(_) => None,
        };
        // WLTEMU_I2C=<bus>[:<hex>],...: print every address offered on
        // those buses, and answer <hex> as a stand-in that prints what it is
        // told (a bring-up trace of what the firmware looks for).
        #[cfg(feature = "std")]
        if let Ok(list) = std::env::var("WLTEMU_I2C") {
            for item in list.split(',').filter(|n| !n.is_empty()) {
                let (name, answer) = match item.split_once(':') {
                    Some((n, a)) => (n, u8::from_str_radix(a, 16).ok()),
                    None => (item, None),
                };
                i2c_buses::open(&options.realize.hosts, name)
                    .and_then(|b| b.attach(Arc::new(tap::I2cProbes::new(name, answer))))
                    .map_err(rs)?;
            }
        }

        let machine =
            rsemu_core::machine::build(spec.name, &source, &registry, &options).map_err(rs)?;
        // WLTEMU_SPI=<bus>: print the bursts on that bus's chip select 0.
        #[cfg(feature = "std")]
        if let Ok(name) = std::env::var("WLTEMU_SPI") {
            use rsemu_bus::spi::{ChipSelect, buses};
            if let Ok(Some(bus)) = buses::get(&options.realize.hosts, &name)
                && let Some(part) = bus.slave(ChipSelect(0))
            {
                bus.detach(ChipSelect(0));
                let tap = tap::SpiLog {
                    name,
                    part,
                    burst: rsemu_core::sync::Mutex::with_rank(
                        rsemu_core::sync::LockRank::LEAF,
                        Vec::new(),
                    ),
                };
                bus.attach(ChipSelect(0), Arc::new(tap)).map_err(rs)?;
            }
        }
        let cpu = cores
            .last()
            .ok_or(Error::Unimplemented("the board has no Cortex-M core"))?;
        let panel = capture::take(&options.realize.hosts)
            .ok_or(Error::Unimplemented("the board has no panel"))?;
        let info = panel.info();
        let surface = Surface::new(PixelFormat::RGBA8888, info.width, info.height);
        let meters = spec
            .entropy
            .iter()
            .map(|path| machine.entropy_meter(path))
            .collect();
        let mut b = Board {
            machine,
            cpu,
            panel,
            surface,
            seen: u64::MAX,
            generation: 0,
            meters,
            touch,
            keys,
            usb,
            optiga: part.last(),
            ble: bles.last(),
            radio: None,
            spi_slave: slaves.last(),
            #[cfg(feature = "std")]
            uart_log,
        };
        b.refresh();
        Ok(b)
    }

    /// Run the BLE part's application on its own machine beside this one
    /// (the board file has a `trezor.ble`).
    pub fn attach_radio(&mut self, radio: super::ble::Radio) -> Result<()> {
        if self.ble.is_none() {
            return Err(Error::Unimplemented("the board has no trezor.ble"));
        }
        radio.set_slave(self.spi_slave.clone());
        self.radio = Some(radio);
        Ok(())
    }

    /// Re-capture the panel if its content changed since the last capture.
    fn refresh(&mut self) {
        let now = self.panel.frame_counter();
        if now != self.seen {
            self.seen = now;
            self.panel.capture(&mut self.surface);
            self.generation += 1;
        }
    }

    /// Unplug and replug: rsemu's cold reset, a power-on (every register to
    /// its reset value, RAM lost) that keeps each part's non-volatile state
    /// (the flash array with its OTP area and option bytes, the OPTIGA's
    /// data objects). The boot chain in flash runs again from the
    /// boardloader stand-in.
    pub fn power_cycle(&mut self) {
        self.machine.reset(rsemu_core::device::ResetKind::Cold);
        self.refresh();
    }

    pub fn run_for(&mut self, ns: u64) -> Result<()> {
        #[cfg(feature = "std")]
        if let Some(r) = self.step_trace(ns) {
            return r;
        }
        // A guest fault or a halted core is the firmware's business and shows
        // on its screen; only a framework error ends the run. With a USB host,
        // in frames, so it looks at the bus once a millisecond.
        let mut left = ns;
        let mut r = Ok(());
        while left > 0 && r.is_ok() {
            let step = if self.usb.is_some() {
                left.min(FRAME_NS)
            } else {
                left
            };
            r = match (&mut self.radio, &self.ble) {
                // The BLE part's machine meets this one every quantum.
                (Some(radio), Some(ble)) => {
                    let mut done = 0;
                    let mut r = Ok(());
                    while done < step && r.is_ok() {
                        let q = (step - done).min(super::ble::QUANTUM_NS);
                        r = self
                            .machine
                            .run_for(GlobalTime::from_nanos(q))
                            .map_err(rs)
                            .and_then(|()| radio.sync(ble, self.machine.now().as_nanos()));
                        done += q;
                    }
                    r
                }
                _ => self
                    .machine
                    .run_for(GlobalTime::from_nanos(step))
                    .map_err(rs),
            };
            if let Some(u) = self.usb.as_mut() {
                u.frame();
            }
            left -= step;
        }
        #[cfg(feature = "std")]
        if let Some((name, port)) = &self.uart_log {
            let out = port.drain();
            if !out.is_empty() {
                let hex: String = out.iter().map(|b| alloc::format!("{b:02x}")).collect();
                std::eprintln!("uart {name} [{}] {hex}", out.len());
            }
        }
        self.refresh();
        r
    }

    /// `WLTEMU_STEP=<µs>`: from that instant of virtual time on, run the
    /// core one instruction at a time, keep the last 64 (PC, xPSR, SP, LR,
    /// r0–r3 and the four words at SP), and when a fault status bit rises
    /// (`CFSR`/`HFSR`), or the PC reaches `WLTEMU_STEP_PC=<hex>`, print them
    /// and exit: the instruction a fault comes
    /// from, before its handler runs over the evidence. A bring-up aid, and
    /// not timing-faithful: while the core steps, the rest of the machine
    /// stands still but for a nanosecond every 256 instructions or while the
    /// core sleeps (the core runs on in it, unrecorded), so a firmware that
    /// waits on a device may take another path than without.
    #[cfg(feature = "std")]
    fn step_trace(&mut self, ns: u64) -> Option<Result<()>> {
        let from: u64 = std::env::var("WLTEMU_STEP").ok()?.parse().ok()?;
        let from = from * 1_000;
        // WLTEMU_STEP_PC=<hex>: stop there too, as on a fault.
        let stop_pc = std::env::var("WLTEMU_STEP_PC")
            .ok()
            .and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok());
        let start = self.machine.now().as_nanos();
        if start + ns <= from {
            return None;
        }
        if start < from
            && let Err(e) = self.machine.run_for(GlobalTime::from_nanos(from - start))
        {
            return Some(Err(rs(e)));
        }
        let end = start + ns;
        let mut ring = std::collections::VecDeque::new();
        let mut n = 0u32;
        while self.machine.now().as_nanos() < end {
            n += 1;
            if self.cpu.is_asleep() || n.is_multiple_of(256) {
                ring.push_back(alloc::string::String::from("(the machine runs 1 ns)"));
                if let Err(e) = self.machine.run_for(GlobalTime::from_nanos(1)) {
                    return Some(Err(rs(e)));
                }
                // The core may have woken and faulted in that nanosecond.
                if !(3..=7).contains(&(self.cpu.xpsr() & 0x1ff)) {
                    continue;
                }
            }
            let c = &self.cpu;
            let sp = c.reg(13);
            let w = |a: u32| self.peek32(a).unwrap_or(0);
            ring.push_back(alloc::format!(
                "pc={:08x} xpsr={:08x} sp={sp:08x} lr={:08x} r0-r3={:08x} {:08x} {:08x} {:08x} [sp]={:08x} {:08x} {:08x} {:08x}",
                c.pc(), c.xpsr(), c.reg(14), c.reg(0), c.reg(1), c.reg(2), c.reg(3),
                w(sp), w(sp + 4), w(sp + 8), w(sp + 12)
            ));
            if ring.len() > 64 {
                ring.pop_front();
            }
            c.step();
            let (cfsr, hfsr) = c.with_sys(|sys| (sys.cfsr, sys.hfsr));
            let reached = stop_pc.is_some_and(|a| c.pc() & !1 == a & !1);
            // Or a fault handler entered (IPSR 3-7): a fault taken in the
            // other Security state sets the other bank's CFSR, or SFSR.
            let entered = (3..=7).contains(&(c.xpsr() & 0x1ff));
            if cfsr | hfsr != 0 || entered || reached {
                std::eprintln!(
                    "WLTEMU_STEP: the last instructions before the {}:",
                    if reached { "stop address" } else { "fault" }
                );
                for l in &ring {
                    std::eprintln!("  {l}");
                }
                // Both banks' fault status, SFSR, and the frame the
                // exception stacked (its PC at +24, xPSR at +28).
                let (cfsr, other, hfsr, sfsr, sfar) =
                    c.with_sys(|sys| (sys.cfsr, sys.bank.cfsr, sys.hfsr, sys.sfsr, sys.sfar));
                let sp = c.reg(13);
                let frame: alloc::vec::Vec<u32> = (0..8)
                    .map(|i| self.peek32(sp + 4 * i).unwrap_or(0))
                    .collect();
                std::eprintln!(
                    "cfsr={cfsr:#x} (other bank {other:#x}) hfsr={hfsr:#x} sfsr={sfsr:#x} sfar={sfar:#x} lr={:#x} frame={frame:08x?}",
                    c.reg(14)
                );
                std::eprintln!("then {}", self.diag());
                std::process::exit(3);
            }
        }
        self.refresh();
        Some(Ok(()))
    }

    /// Bytes the device sent on its IN endpoint since the last call.
    pub fn usb_take(&mut self) -> alloc::boxed::Box<[u8]> {
        self.usb.as_mut().map_or_else(
            || alloc::boxed::Box::from([]),
            |u| core::mem::take(&mut u.received).into_boxed_slice(),
        )
    }

    /// Queue bytes for the device's OUT endpoint, in 64-byte packets.
    pub fn usb_ready(&self) -> bool {
        self.usb.as_ref().is_some_and(UsbHost::ready)
    }

    pub fn usb_send(&mut self, data: &[u8]) {
        if let Some(u) = self.usb.as_mut() {
            for chunk in data.chunks(64) {
                u.outgoing.push(chunk.to_vec());
            }
        }
    }

    /// The board's save-state section (`wallet::state`): the machine and
    /// the USB host. `tag` names the board's layout.
    pub fn save(&self, tag: &str) -> Result<Vec<u8>> {
        crate::wallet::state::board_section(tag, &self.machine, |w| {
            w.bool(self.usb.is_some());
            if let Some(u) = &self.usb {
                u.save(w)?;
            }
            w.bool(self.radio.is_some());
            if let Some(r) = &self.radio {
                r.save(w)?;
            }
            Ok(())
        })
    }

    /// Load what [`Board::save`] wrote.
    pub fn load(&mut self, tag: &str, bytes: &[u8]) -> Result<()> {
        let usb = &mut self.usb;
        let radio = &mut self.radio;
        crate::wallet::state::load_board_section(tag, bytes, &mut self.machine, |r| {
            if r.bool()? != usb.is_some() {
                return Err(Error::State(
                    "the save state's board has another USB".into(),
                ));
            }
            if let Some(u) = usb.as_mut() {
                u.load(r)?;
            }
            if r.bool()? != radio.is_some() {
                return Err(Error::State(
                    "the save state's board has another BLE part".into(),
                ));
            }
            if let Some(b) = radio.as_mut() {
                b.load(r)?;
            }
            Ok(())
        })?;
        self.seen = u64::MAX;
        self.refresh();
        Ok(())
    }

    pub fn frame(&self) -> Frame<'_> {
        Frame {
            width: self.surface.width() as u16,
            height: self.surface.height() as u16,
            rgba: self.surface.pixels(),
            generation: self.generation,
        }
    }

    /// Put finger 0 at display position `(x, y)`, or lift it there.
    pub fn touch(&self, x: u16, y: u16, down: bool) {
        if let Some(p) = &self.touch {
            p.set(0, down, x, y);
        }
    }

    /// Press or release the button the fragment's keypad names `name`.
    pub fn press(&self, name: &str, down: bool) {
        if let Some(k) = &self.keys {
            k.press(name, down);
        }
    }

    /// A debugger's read of a 32-bit word of the MCU's address space: no
    /// side effects on a peripheral that models them. `None` where nothing
    /// answers.
    pub fn peek32(&self, addr: u32) -> Option<u32> {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem")?;
        mem.read(u64::from(addr), Width::U32, MemAttrs::DEBUG)
            .ok()
            .map(|v| v as u32)
    }

    pub fn entropy(&self) -> Vec<EntropyCount> {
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

    /// A debugger's write of a 32-bit word of the MCU's address space (for
    /// tests: driving a pin as firmware would).
    #[cfg(test)]
    pub fn poke32(&self, addr: u32, value: u32) {
        use rsemu_core::space::MemAttrs;
        use rsemu_core::value::Width;
        let mem = self.machine.space("mem").expect("the MCU's space");
        mem.write(
            u64::from(addr),
            Width::U32,
            u64::from(value),
            MemAttrs::DEFAULT,
        )
        .expect("an answering register");
    }

    /// Whether the board's OPTIGA is held in reset by its `rst` pin.
    pub fn optiga_held_in_reset(&self) -> bool {
        self.optiga.as_ref().is_some_and(|p| p.held_in_reset())
    }

    pub fn diag(&self) -> String {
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
        if self.optiga_held_in_reset() {
            s += " optiga=held-in-reset";
        }
        let (cfsr, hfsr, bfar, mmfar, vtor) = self
            .cpu
            .with_sys(|sys| (sys.cfsr, sys.hfsr, sys.bfar, sys.mmfar, sys.vtor));
        if cfsr | hfsr != 0 {
            s += &alloc::format!(" cfsr={cfsr:#010x} hfsr={hfsr:#010x} bfar={bfar:#010x}");
            // CFSR.MMARVALID: MMFAR holds the address a MemManage fault hit.
            if cfsr & 0x80 != 0 {
                s += &alloc::format!(" mmfar={mmfar:#010x}");
            }
        }
        s += &alloc::format!(" vtor={vtor:#010x}");
        if let Some(u) = &self.usb {
            s += &u.describe();
        }
        // WLTEMU_BLE=1: what the BLE co-processor stand-in was told and
        // said since the last line.
        #[cfg(feature = "std")]
        if std::env::var_os("WLTEMU_BLE").is_some()
            && let Some(ble) = &self.ble
        {
            for l in ble.take_log() {
                s += &alloc::format!(" [ble {l}]");
            }
            if let Some(r) = &self.radio {
                s += &alloc::format!(
                    " ble-app={} ble-pc={:#x} ble-pins={:08x}",
                    r.running(),
                    r.pc(),
                    r.levels()
                );
                if let Some(sl) = &self.spi_slave {
                    s += &alloc::format!(" spi1=[{}]", sl.describe());
                }
                for (mosi, miso) in r.take_spi() {
                    let hex = |b: &[u8]| -> String {
                        // Trailing zeros cut: the frames are fixed-size.
                        let end = b.iter().rposition(|&x| x != 0).map_or(0, |e| e + 1);
                        b[..end].iter().map(|x| alloc::format!("{x:02x}")).collect()
                    };
                    s += &alloc::format!(
                        " [ble spi {} > {} < {}]",
                        mosi.len(),
                        hex(&mosi),
                        hex(&miso)
                    );
                }
                // WLTEMU_BLE_PEEK=<hex>,...: words of the nRF52's map.
                if let Ok(list) = std::env::var("WLTEMU_BLE_PEEK") {
                    use rsemu_core::space::MemAttrs;
                    use rsemu_core::value::Width;
                    if let Some(mem) = r.machine().space("mem") {
                        for a in list.split(',') {
                            let Ok(addr) =
                                u64::from_str_radix(a.trim().trim_start_matches("0x"), 16)
                            else {
                                continue;
                            };
                            match mem.read(addr, Width::U32, MemAttrs::DEBUG) {
                                Ok(v) => s += &alloc::format!(" [ble:{addr:x}]={v:08x}"),
                                Err(_) => s += &alloc::format!(" [ble:{addr:x}]=-"),
                            }
                        }
                    }
                }
            }
        }
        // WLTEMU_PEEK=<hex>,<hex>,...: the 32-bit words at those addresses,
        // read as a debugger reads them (a bring-up aid, as on the Coldcard).
        #[cfg(feature = "std")]
        if let Ok(list) = std::env::var("WLTEMU_PEEK") {
            for a in list.split(',') {
                let Ok(addr) = u32::from_str_radix(a.trim().trim_start_matches("0x"), 16) else {
                    continue;
                };
                match self.peek32(addr) {
                    Some(v) => s += &alloc::format!(" [{addr:x}]={v:08x}"),
                    None => s += &alloc::format!(" [{addr:x}]=-"),
                }
            }
        }
        // WLTEMU_EXC=1: whether the core sleeps, and the exceptions taken so
        // far by vector (counted from the first diagnostics line on), as on
        // the Coldcard.
        #[cfg(feature = "std")]
        if std::env::var_os("WLTEMU_EXC").is_some() {
            use rsemu_core::device::Device as _;
            rsemu_core::trace::enable(rsemu_core::trace::Channel::EXC);
            // SysTick's CSR and reload, and PRIMASK (the SCS is not on the
            // debug read path), and r0-r7.
            let (csr, rvr) = self.cpu.with_sys(|sys| (sys.syst_csr, sys.syst_rvr));
            s += &alloc::format!(" syst={csr:#x}/{rvr} primask={}", self.cpu.regs().primask);
            // The coprocessor access of both states: CPACR (live bank, then
            // the other), NSACR, and both banks' CFSR.
            let (cpacr, cpacr_other, nsacr, cfsr, cfsr_other) = self.cpu.with_sys(|sys| {
                (
                    sys.cpacr,
                    sys.bank.cpacr,
                    sys.nsacr,
                    sys.cfsr,
                    sys.bank.cfsr,
                )
            });
            s += &alloc::format!(
                " cpacr={cpacr:#x}/{cpacr_other:#x} nsacr={nsacr:#x} cfsr={cfsr:#x}/{cfsr_other:#x}"
            );
            s += &alloc::format!(
                " r0-r7={:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
                self.cpu.reg(0),
                self.cpu.reg(1),
                self.cpu.reg(2),
                self.cpu.reg(3),
                self.cpu.reg(4),
                self.cpu.reg(5),
                self.cpu.reg(6),
                self.cpu.reg(7)
            );
            let regs = self.cpu.regs();
            let (prio, prigroup, ccr, en) = self.cpu.with_sys(|sys| {
                (
                    [sys.priority[11], sys.priority[14], sys.priority[15]],
                    sys.prigroup,
                    sys.ccr,
                    [sys.enable[0], sys.enable[1], sys.enable[2]],
                )
            });
            s += &alloc::format!(
                " basepri={:#x} control={:#x} prio(svc,pendsv,systick)={:?} prigroup={prigroup} ccr={ccr:#x} nvic-en={:08x}{:08x}{:08x}",
                regs.basepri,
                regs.control,
                prio,
                en[2],
                en[1],
                en[0]
            );
            s += &alloc::format!(" asleep={} exc=", self.cpu.is_asleep());
            for e in self.cpu.exceptions().unwrap_or_default() {
                s += &alloc::format!("{}:{} ", e.name, e.count);
            }
        }
        s += &crate::board::jit_diag(&self.cpu);
        s
    }
}
