//! The Safe 7's Bluetooth co-processor: an nRF52832 [?] running the "Trezor
//! BLE Gateway" application the firmware carries, on a second rsemu machine
//! beside the STM32U5G9, behind a **protocol-level stand-in for its
//! bootloader** (CLAUDE.md, *Accuracy is the product*).
//!
//! # The part and its programs (black-box)
//!
//! Every Safe 7 firmware carries the co-processor's application as an
//! MCUboot image (`3D B8 F3 96`; "Trezor BLE Gateway v1.0.2", nRF Connect
//! SDK 2.9.1, Zephyr 3.7.99; [`carried_image`]). From the image itself:
//!
//! * it is linked for slot 0 at `0x0000E000` (header `0x200` bytes, vectors
//!   at `0xE200`): 73 pointers land on string starts with that base, at most
//!   36 with any other 256-byte page;
//! * its vector table has 16 + 39 entries, the nRF52832's (nRF52832 PS v1.4
//!   §15, the instantiation table), and its initial SP (`0x20007680`) fits
//!   the 52832's 64 KiB; the devicetree names it carries are `uart@40002000`
//!   (UARTE0), `spi@40003000` (SPIM0), `gpio@50000000` (one port);
//! * its UARTE0 runs at 1 Mbaud with flow control (`BAUDRATE` =
//!   `0x10000000`, `CONFIG.HWFC`), TXD P0.06, RTS P0.07, CTS P0.08, RXD P0.09;
//!   SPIM0 is a master on SCK P0.03, MOSI P0.01, MISO P0.02 (its chip
//!   select a GPIO [?], P0.00); it watches P0.12 (GPIOTE, rising) and P0.14
//!   (`SENSE` high), and drives P0.25 and P0.29 (read back from the
//!   registers it leaves programmed, run here).
//!
//! The bootloader (MCUboot with serial recovery, by the protocol it speaks) is
//! not published.
//!
//! # What the firmware does with it
//!
//! About 1.7 s after reset the firmware drives PE15 high, pulses PG0 low for
//! 50 ms and lets PE15 fall 100 ms after PG0 rises again: the part's reset
//! (`reset`, active low [?]) and a line it samples at reset to stay in its
//! bootloader (`boot`, high [?]). It then asks, on USART3 at 1 Mbaud, with
//! MCUmgr's SMP over the serial transport, *image state, read*; answered, it
//! resets the part again with `boot` low, into its application.
//!
//! # What is modelled
//!
//! * [`Ble`], in the U5's machine (`trezor.ble`): the part's pins as the
//!   U5's board sees them, and its end of the USART3 link. In reset it says
//!   nothing and drops what it is sent; out of reset it is in its bootloader
//!   when `boot` was high at the release, in its application otherwise.
//! * The bootloader: **a stand-in**. MCUmgr's SMP over the serial console
//!   (the `06 09` / `04 14` line framing, Base64, a big-endian length,
//!   CRC-16/XMODEM), and the image-management *state read*, answered with
//!   slot 0 holding the image the firmware carries (an up-to-date device).
//!   Anything else is logged and not answered (no upload).
//! * The application: **the real one**, on rsemu's `nrf52832` ([`Radio`]),
//!   started from reset each time `reset` rises with `boot` low. Its UARTE0
//!   port is bridged to the USART3 link and its pins to the U5's, every
//!   [`QUANTUM_NS`] of virtual time, both machines stepping in lockstep (the
//!   two are deterministic, and so is the exchange; pin changes are passed
//!   on in order, so a pulse shorter than a quantum still arrives). Its
//!   SPIM0 clocks the U5's SPI1 frame by frame, synchronously, through
//!   [`super::spi_slave`].
//!
//! The two machines and the bridge are a STOP-GAP for rsemu#252 (an
//! `nrf52832-chip` template would put the part on the U5's own board, its
//! UARTE on a `bus::uart` link), and the U5's SPI1 for rsemu#251 (SPI slave
//! mode).
//!
//! Not modelled: the radio's air (rsemu's packet-level RADIO is there, with
//! no peer; the application never started it in the runs so far), UART flow
//! control, an image upload to the bootloader.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use rsemu_bus::uart::{LinkEnd, Side, links};
use rsemu_core::clock::GlobalTime;
use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind, SinkPin};
use rsemu_core::host::chardev::{CharDevice, CharPort};
use rsemu_core::machine::realize::Instance;
use rsemu_core::machine::validate::{ClassSchema, ClassTable, PortDir, PropSchema};
use rsemu_core::machine::{Bindings, BuildOptions, Machine};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::sched::{Budget, Consumed};
use rsemu_core::state::{ChunkReader, ChunkWriter, Sink, Source};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::wire::{Level, WireId, WireSink, WireSource};

use crate::{Error, Result};

/// The class name a board file writes.
pub const CLASS_NAME: &str = "trezor.ble";
/// The class of the pins' other end, in the nRF52's machine.
pub const PINS_CLASS: &str = "trezor.ble-pins";
/// The reset input, active low [?].
pub const RESET_PIN: &str = "reset";
/// The line sampled at reset: high stays in the bootloader [?].
pub const BOOT_PIN: &str = "boot";

/// How often the two machines meet: what each side's pins and bytes can lag
/// the other's by. 50 µs is five characters at 1 Mbaud.
pub const QUANTUM_NS: u64 = 50_000;

/// The SMP serial transport's first-line and continuation markers.
const START: [u8; 2] = [0x06, 0x09];
const CONT: [u8; 2] = [0x04, 0x14];
/// The longest line the transport sends (markers and newline included).
const LINE_MAX: usize = 127;
/// The most bytes kept while waiting for a newline.
const RX_MAX: usize = 4096;
/// The most log entries kept.
const LOG_MAX: usize = 4096;
/// The sink line numbers of the two control inputs; `in0_N` is line N.
const LINE_RESET: u32 = 100;
const LINE_BOOT: u32 = 101;

/// SMP operations.
const OP_READ: u8 = 0;
const OP_READ_RSP: u8 = 1;
const OP_WRITE_RSP: u8 = 3;
/// The image-management group and its *state* command.
const GROUP_IMAGE: u16 = 1;
const IMAGE_STATE: u8 = 0;

/// Which program the part runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Held in reset.
    Reset,
    /// Its bootloader (MCUmgr serial recovery; the stand-in).
    Bootloader,
    /// Its application (on [`Radio`] when the board has one).
    App,
}

impl Mode {
    fn code(self) -> u32 {
        match self {
            Mode::Reset => 0,
            Mode::Bootloader => 1,
            Mode::App => 2,
        }
    }

    fn from_code(c: u32) -> Option<Mode> {
        Some(match c {
            0 => Mode::Reset,
            1 => Mode::Bootloader,
            2 => Mode::App,
            _ => return None,
        })
    }
}

#[derive(Debug)]
struct State {
    mode: Mode,
    /// How many times the part has left reset into its application.
    boots: u64,
    /// The level on `boot` (high = true).
    boot: bool,
    /// The levels the U5 drives onto the part's inputs (`in0_N`).
    inputs: u32,
    /// Their changes since the application last looked, in order (a pulse
    /// shorter than [`QUANTUM_NS`] still reaches it).
    edges: Vec<(u8, bool)>,
    /// Bytes from the MCU not yet cut into lines (bootloader).
    rx: Vec<u8>,
    /// The SMP packet being assembled from continuation lines.
    packet: Vec<u8>,
    /// Bytes on their way to the MCU.
    tx: VecDeque<u8>,
    /// Bytes from the MCU for the application.
    to_app: VecDeque<u8>,
    /// What the part was told and said, for a bring-up trace.
    log: Vec<String>,
    /// Slot 0: the image's version string and SHA-256.
    version: String,
    hash: Vec<u8>,
}

impl State {
    fn new(version: String, hash: Vec<u8>) -> State {
        State {
            // Out of reset, in its application, until the lines say
            // otherwise (a part whose reset line no net drives).
            mode: Mode::App,
            boots: 0,
            boot: false,
            inputs: 0,
            edges: Vec::new(),
            rx: Vec::new(),
            packet: Vec::new(),
            tx: VecDeque::new(),
            to_app: VecDeque::new(),
            log: Vec::new(),
            version,
            hash,
        }
    }

    fn note(&mut self, s: String) {
        if self.log.len() < LOG_MAX {
            self.log.push(s);
        }
    }

    /// Bytes from the MCU.
    fn take(&mut self, bytes: &[u8]) {
        match self.mode {
            Mode::Reset => {}
            Mode::App => {
                self.note(alloc::format!("app <- {}", hex(bytes)));
                self.to_app.extend(bytes);
            }
            Mode::Bootloader => {
                self.rx.extend_from_slice(bytes);
                while let Some(nl) = self.rx.iter().position(|&b| b == b'\n') {
                    let line: Vec<u8> = self.rx.drain(..=nl).collect();
                    self.line(&line[..line.len() - 1]);
                }
                if self.rx.len() > RX_MAX {
                    self.rx.clear();
                }
            }
        }
    }

    /// One line of the SMP serial transport, without its newline.
    fn line(&mut self, line: &[u8]) {
        let (first, body) = if line.starts_with(&START) {
            (true, &line[2..])
        } else if line.starts_with(&CONT) {
            (false, &line[2..])
        } else {
            self.note(alloc::format!("boot <- (not SMP) {}", hex(line)));
            return;
        };
        let Some(bytes) = base64_decode(body) else {
            self.note(alloc::format!("boot <- (bad base64) {}", hex(line)));
            return;
        };
        if first {
            self.packet = bytes;
        } else {
            self.packet.extend_from_slice(&bytes);
        }
        let Some(&[hi, lo]) = self
            .packet
            .get(..2)
            .map(|b| <&[u8; 2]>::try_from(b).unwrap())
        else {
            return;
        };
        let len = usize::from(u16::from_be_bytes([hi, lo]));
        if self.packet.len() < 2 + len {
            return;
        }
        let packet = core::mem::take(&mut self.packet);
        let body = &packet[2..2 + len];
        if len < 2 || crc16(&body[..len - 2]) != u16::from_be_bytes([body[len - 2], body[len - 1]])
        {
            self.note(alloc::format!("boot <- (bad CRC) {}", hex(body)));
            return;
        }
        let smp = &body[..len - 2];
        self.note(alloc::format!("boot <- smp {}", hex(smp)));
        if let Some(reply) = self.smp(smp) {
            self.note(alloc::format!("boot -> smp {}", hex(&reply)));
            let framed = frame(&reply);
            self.tx.extend(framed);
        }
    }

    /// The answer to one SMP request (header and CBOR body), if any.
    fn smp(&self, req: &[u8]) -> Option<Vec<u8>> {
        let hdr: &[u8; 8] = req.get(..8)?.try_into().ok()?;
        let op = hdr[0] & 7;
        let group = u16::from_be_bytes([hdr[4], hdr[5]]);
        let (seq, id) = (hdr[6], hdr[7]);
        let body = match (op, group, id) {
            (OP_READ, GROUP_IMAGE, IMAGE_STATE) => self.image_state(),
            _ => return None,
        };
        let rsp_op = if op == OP_READ {
            OP_READ_RSP
        } else {
            OP_WRITE_RSP
        };
        let mut out = vec![rsp_op, hdr[1]];
        out.extend_from_slice(&(body.len() as u16).to_be_bytes());
        out.extend_from_slice(&group.to_be_bytes());
        out.extend_from_slice(&[seq, id]);
        out.extend_from_slice(&body);
        Some(out)
    }

    /// `{"images": [{slot 0, this version and hash, bootable, confirmed,
    /// active}], "splitStatus": 0}` (MCUmgr's image-state response).
    fn image_state(&self) -> Vec<u8> {
        let mut c = Cbor::default();
        c.map(2);
        c.text("images");
        c.array(1);
        c.map(8);
        c.text("slot");
        c.uint(0);
        c.text("version");
        c.text(&self.version);
        c.text("hash");
        c.bytes(&self.hash);
        c.text("bootable");
        c.bool(true);
        c.text("pending");
        c.bool(false);
        c.text("confirmed");
        c.bool(true);
        c.text("active");
        c.bool(true);
        c.text("permanent");
        c.bool(false);
        c.text("splitStatus");
        c.uint(0);
        c.0
    }
}

/// A minimal CBOR encoder (RFC 8949 §3): what the answers need.
#[derive(Default)]
struct Cbor(Vec<u8>);

impl Cbor {
    fn head(&mut self, major: u8, n: u64) {
        let m = major << 5;
        match n {
            0..=23 => self.0.push(m | n as u8),
            24..=0xff => self.0.extend_from_slice(&[m | 24, n as u8]),
            0x100..=0xffff => {
                self.0.push(m | 25);
                self.0.extend_from_slice(&(n as u16).to_be_bytes());
            }
            0x1_0000..=0xffff_ffff => {
                self.0.push(m | 26);
                self.0.extend_from_slice(&(n as u32).to_be_bytes());
            }
            _ => {
                self.0.push(m | 27);
                self.0.extend_from_slice(&n.to_be_bytes());
            }
        }
    }
    fn uint(&mut self, n: u64) {
        self.head(0, n);
    }
    fn bytes(&mut self, b: &[u8]) {
        self.head(2, b.len() as u64);
        self.0.extend_from_slice(b);
    }
    fn text(&mut self, s: &str) {
        self.head(3, s.len() as u64);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn array(&mut self, n: u64) {
        self.head(4, n);
    }
    fn map(&mut self, n: u64) {
        self.head(5, n);
    }
    fn bool(&mut self, b: bool) {
        self.0.push(if b { 0xf5 } else { 0xf4 });
    }
}

/// CRC-16/XMODEM (poly 0x1021, init 0), as the SMP serial transport uses.
fn crc16(b: &[u8]) -> u16 {
    let mut c: u16 = 0;
    for &x in b {
        c ^= u16::from(x) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 {
                (c << 1) ^ 0x1021
            } else {
                c << 1
            };
        }
    }
    c
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i)) as usize & 63]);
            } else {
                out.push(b'=');
            }
        }
    }
    out
}

fn base64_decode(s: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &ch in s {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// One SMP packet on the serial transport: length, packet, CRC, Base64, cut
/// into lines of at most [`LINE_MAX`] bytes.
fn frame(packet: &[u8]) -> Vec<u8> {
    let mut raw = ((packet.len() + 2) as u16).to_be_bytes().to_vec();
    raw.extend_from_slice(packet);
    raw.extend_from_slice(&crc16(packet).to_be_bytes());
    let text = base64_encode(&raw);
    // Whole 4-character groups per line, markers and newline included.
    let per = (LINE_MAX - 3) / 4 * 4;
    let mut out = Vec::new();
    for (i, chunk) in text.chunks(per).enumerate() {
        out.extend_from_slice(if i == 0 { &START } else { &CONT });
        out.extend_from_slice(chunk);
        out.push(b'\n');
    }
    out
}

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 3);
    for (i, x) in b.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s += &alloc::format!("{x:02x}");
    }
    s
}

/// `in0_N` / `p0_N`: the pin number.
fn pin_number(port: &str, prefix: &str) -> Option<u32> {
    let n: u32 = port.strip_prefix(prefix)?.parse().ok()?;
    (n < 32).then_some(n)
}

/// The part as the U5's board sees it: its pins and its end of the USART
/// link.
pub struct Ble {
    line: Arc<LinkEnd>,
    state: Arc<Mutex<State>>,
    sink: Arc<Lines>,
    /// The application's outputs into the U5's board (`p0_N`).
    outputs: Mutex<Vec<Option<WireSource>>>,
}

impl fmt::Debug for Ble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ble").finish_non_exhaustive()
    }
}

/// The part's input lines as their nets see them.
struct Lines {
    state: Arc<Mutex<State>>,
}

impl fmt::Debug for Lines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BleLines")
    }
}

impl WireSink for Lines {
    fn set_level(&self, _src: WireId, line: u32, level: Level) {
        let mut s = self.state.lock();
        let high = level.is_high();
        match line {
            LINE_BOOT => s.boot = high,
            LINE_RESET => {
                let was = s.mode;
                s.mode = if !high {
                    Mode::Reset
                } else if was == Mode::Reset {
                    if s.boot { Mode::Bootloader } else { Mode::App }
                } else {
                    was
                };
                if s.mode != was {
                    s.rx.clear();
                    s.packet.clear();
                    s.tx.clear();
                    s.to_app.clear();
                    if s.mode == Mode::App {
                        s.boots += 1;
                    }
                    let m = s.mode;
                    s.note(alloc::format!("mode {m:?}"));
                }
            }
            n if n < 32 => {
                let was = s.inputs & (1 << n) != 0;
                if was != high {
                    s.inputs ^= 1 << n;
                    if s.edges.len() < LOG_MAX {
                        s.edges.push((n as u8, high));
                    }
                    s.note(alloc::format!("in0_{n} {}", u8::from(high)));
                }
            }
            _ => {}
        }
    }
}

impl Ble {
    fn new(props: &Props) -> rsemu_core::Result<Ble> {
        let mut r = props.reader();
        let link = r.require_str("link")?.to_string();
        let side = r.or_enum("side", "b", &["a", "b"])?;
        let version = r.or_str("version", "0.0.0")?.to_string();
        let hash_hex = r.or_str("hash", "")?.to_string();
        r.finish()?;
        let hash = (0..hash_hex.len() / 2)
            .map(|i| u8::from_str_radix(&hash_hex[2 * i..2 * i + 2], 16))
            .collect::<core::result::Result<Vec<u8>, _>>()
            .map_err(|_| {
                rsemu_core::Error::Property(String::from("trezor.ble: `hash` is not hex"))
            })?;
        let state = Arc::new(Mutex::with_rank(
            LockRank::DEVICE,
            State::new(version, hash),
        ));
        Ok(Ble {
            line: links::attach(props, &link)?.end(Side::parse(side).unwrap_or(Side::B)),
            sink: Arc::new(Lines {
                state: Arc::clone(&state),
            }),
            outputs: Mutex::with_rank(LockRank::DEVICE, (0..32).map(|_| None).collect()),
            state,
        })
    }

    /// The trace so far, oldest first, and forget it.
    pub fn take_log(&self) -> Vec<String> {
        core::mem::take(&mut self.state.lock().log)
    }

    /// Which program the part runs, and how many times it has started its
    /// application.
    pub fn mode(&self) -> (Mode, u64) {
        let s = self.state.lock();
        (s.mode, s.boots)
    }

    /// The levels the U5 drives onto the part's inputs, bit N for P0.N.
    pub fn inputs(&self) -> u32 {
        self.state.lock().inputs
    }

    /// The changes on the part's inputs since the last call, in order.
    fn take_edges(&self) -> Vec<(u8, bool)> {
        core::mem::take(&mut self.state.lock().edges)
    }

    /// Bytes the U5 sent the application, oldest first.
    fn take_for_app(&self) -> Vec<u8> {
        self.state.lock().to_app.drain(..).collect()
    }

    /// Bytes the application sends the U5.
    fn app_sent(&self, bytes: &[u8]) {
        let mut s = self.state.lock();
        s.note(alloc::format!("app -> {}", hex(bytes)));
        s.tx.extend(bytes);
    }

    /// Drive the application's output pin `n` into the U5's board, or let
    /// it go (`None`: an nRF52 in reset has its pins as inputs).
    fn drive(&self, n: u32, level: Option<bool>) {
        let outputs = self.outputs.lock();
        if let Some(Some(src)) = outputs.get(n as usize) {
            match level {
                Some(l) => {
                    src.set(Level::from_bool(l));
                }
                None => {
                    src.release();
                }
            }
        }
    }

    fn pump(&self) {
        let mut buf = [0u8; 256];
        let out: Vec<u8> = {
            let mut s = self.state.lock();
            loop {
                let n = self.line.read(&mut buf);
                if n == 0 {
                    break;
                }
                s.take(&buf[..n]);
            }
            s.tx.iter().copied().collect()
        };
        if out.is_empty() {
            return;
        }
        // Outside the lock: the far end may answer at once.
        let sent = self.line.write(&out);
        let mut s = self.state.lock();
        let sent = sent.min(s.tx.len());
        s.tx.drain(..sent);
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: 3,
    summary: "the Trezor Safe 7's BLE co-processor as its board sees it (pins, USART link; bootloader stand-in)",
    properties: &[
        PropertySpec {
            name: "link",
            kind: ValueKind::Str,
            required: true,
            summary: "the serial link to the MCU's USART, by name",
        },
        PropertySpec {
            name: "side",
            kind: ValueKind::Str,
            required: false,
            summary: "which end of the link this is (default \"b\")",
        },
        PropertySpec {
            name: "version",
            kind: ValueKind::Str,
            required: false,
            summary: "the version of the application in slot 0, as MCUmgr prints it",
        },
        PropertySpec {
            name: "hash",
            kind: ValueKind::Str,
            required: false,
            summary: "the SHA-256 of the image in slot 0 (its MCUboot hash TLV), in hex",
        },
    ],
    construct: |props| Ok(Box::new(Ble::new(props)?)),
};

impl Device for Ble {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, kind: ResetKind) {
        if kind.is_power_on() {
            let mut s = self.state.lock();
            s.rx.clear();
            s.packet.clear();
            s.tx.clear();
            s.to_app.clear();
        }
    }

    fn sink(&self, port: &str, _sources: &[WireId]) -> Option<SinkPin> {
        let line = match port {
            RESET_PIN => LINE_RESET,
            BOOT_PIN => LINE_BOOT,
            p => pin_number(p, "in0_")?,
        };
        Some(SinkPin {
            sink: Arc::clone(&self.sink) as Arc<dyn WireSink>,
            line,
        })
    }

    fn connect(&self, port: &str, source: WireSource) -> rsemu_core::Result<()> {
        let n = pin_number(port, "p0_").ok_or_else(|| rsemu_core::Error::Config {
            at: port.to_string(),
            message: "trezor.ble drives only p0_0 .. p0_31".to_string(),
        })?;
        self.outputs.lock()[n as usize] = Some(source);
        Ok(())
    }

    fn is_runnable(&self) -> bool {
        true
    }

    fn run(&self, budget: Budget) -> Consumed {
        self.pump();
        Consumed::new(budget.ticks)
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        {
            let s = self.state.lock();
            w.write_u32(s.mode.code())?;
            w.write_u64(s.boots)?;
            w.write_bool(s.boot)?;
            w.write_u32(s.inputs)?;
            w.write_bytes(&s.rx)?;
            w.write_bytes(&s.packet)?;
            let tx: Vec<u8> = s.tx.iter().copied().collect();
            w.write_bytes(&tx)?;
            let to_app: Vec<u8> = s.to_app.iter().copied().collect();
            w.write_bytes(&to_app)?;
            w.write_bytes(&edges_bytes(&s.edges))?;
        }
        self.line.save_in_flight(w)
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let mode = Mode::from_code(r.read_u32()?).ok_or_else(|| {
            rsemu_core::Error::State(String::from("a BLE part in an unknown mode"))
        })?;
        let boots = r.read_u64()?;
        let boot = r.read_bool()?;
        let inputs = r.read_u32()?;
        let rx = r.read_bytes()?.to_vec();
        let packet = r.read_bytes()?.to_vec();
        let tx = r.read_bytes()?.iter().copied().collect();
        let to_app = r.read_bytes()?.iter().copied().collect();
        let edges = bytes_edges(r.read_bytes()?);
        self.line.load_in_flight(r)?;
        let mut s = self.state.lock();
        s.mode = mode;
        s.boots = boots;
        s.boot = boot;
        s.inputs = inputs;
        s.rx = rx;
        s.packet = packet;
        s.tx = tx;
        s.to_app = to_app;
        s.edges = edges;
        Ok(())
    }
}

impl Instance for Ble {}

/// Add the class to a build. `keep` sees every instance constructed.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
    keep: impl Fn(&Arc<Ble>) + Send + Sync + 'static,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    let mut schema = ClassSchema::new(CLASS_NAME)
        .prop(PropSchema::new("link", ValueKind::Str).required())
        .prop(PropSchema::new("side", ValueKind::Str))
        .prop(PropSchema::new("version", ValueKind::Str))
        .prop(PropSchema::new("hash", ValueKind::Str))
        .port(RESET_PIN, PortDir::In)
        .port(BOOT_PIN, PortDir::In);
    for n in 0..32 {
        schema = schema
            .port(alloc::format!("in0_{n}"), PortDir::In)
            .port(alloc::format!("p0_{n}"), PortDir::Out);
    }
    classes.insert(schema);
    bindings.bind(CLASS_NAME, move |props| {
        let dev = Arc::new(Ble::new(props)?);
        keep(&dev);
        Ok(dev)
    })
}

// ---------------------------------------------------------------------------
// The application, on its own machine
// ---------------------------------------------------------------------------

/// The pins' other end, in the nRF52's machine: what its GPIO drives
/// (`p0_N`, sinks) and what it is driven with (`in0_N`, sources).
struct Pins {
    levels: Mutex<u32>,
    /// The changes since the U5's board last looked, in order.
    edges: Mutex<Vec<(u8, bool)>>,
    sources: Mutex<Vec<Option<WireSource>>>,
}

impl fmt::Debug for Pins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BlePins")
    }
}

impl WireSink for Pins {
    fn set_level(&self, _src: WireId, line: u32, level: Level) {
        let mut l = self.levels.lock();
        let was = *l;
        if level.is_high() {
            *l |= 1 << line;
        } else {
            *l &= !(1 << line);
        }
        if *l != was {
            let mut e = self.edges.lock();
            if e.len() < LOG_MAX {
                e.push((line as u8, level.is_high()));
            }
        }
    }
}

/// The device wrapper of [`Pins`]. Its levels are saved: they are what each
/// change of the GPIO is compared with, so a state loaded with them at zero
/// lost the next falling edge of a pin the application held high (found by
/// `tests/save_state.rs`, the Safe 7 across both machines).
struct PinsDevice(Arc<Pins>);

impl fmt::Debug for PinsDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BlePinsDevice")
    }
}

static PINS: DeviceClass = DeviceClass {
    name: PINS_CLASS,
    version: 2,
    summary: "the nRF52's end of the Safe 7's board wiring (wltemu's bridge between two machines)",
    properties: &[],
    construct: |_| {
        Ok(Box::new(PinsDevice(Arc::new(Pins {
            levels: Mutex::with_rank(LockRank::DEVICE, 0),
            edges: Mutex::with_rank(LockRank::LEAF, Vec::new()),
            sources: Mutex::with_rank(LockRank::DEVICE, (0..32).map(|_| None).collect()),
        }))))
    },
};

impl Device for PinsDevice {
    fn class(&self) -> &'static DeviceClass {
        &PINS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, _kind: ResetKind) {}

    fn sink(&self, port: &str, _sources: &[WireId]) -> Option<SinkPin> {
        Some(SinkPin {
            sink: Arc::clone(&self.0) as Arc<dyn WireSink>,
            line: pin_number(port, "p0_")?,
        })
    }

    fn connect(&self, port: &str, source: WireSource) -> rsemu_core::Result<()> {
        let n = pin_number(port, "in0_").ok_or_else(|| rsemu_core::Error::Config {
            at: port.to_string(),
            message: "trezor.ble-pins drives only in0_0 .. in0_31".to_string(),
        })?;
        self.0.sources.lock()[n as usize] = Some(source);
        Ok(())
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        w.write_u32(*self.0.levels.lock())?;
        w.write_bytes(&edges_bytes(&self.0.edges.lock()))
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let levels = r.read_u32()?;
        let edges = bytes_edges(r.read_bytes()?);
        *self.0.levels.lock() = levels;
        *self.0.edges.lock() = edges;
        Ok(())
    }
}

impl Instance for PinsDevice {}

/// Pin changes as a save state keeps them: a line and a level per pair.
fn edges_bytes(edges: &[(u8, bool)]) -> Vec<u8> {
    edges.iter().flat_map(|&(n, h)| [n, u8::from(h)]).collect()
}

/// What [`edges_bytes`] wrote.
fn bytes_edges(b: &[u8]) -> Vec<(u8, bool)> {
    b.as_chunks::<2>()
        .0
        .iter()
        .map(|&[n, h]| (n, h != 0))
        .collect()
}

/// What the application clocks out of SPIM0 (its chip select 0 on bus
/// `spi0`): the U5's SPI1, a slave ([`super::spi_slave`], a stop-gap), takes
/// each frame and answers it; the bursts are kept for the trace.
struct SpiSide {
    slave: Mutex<Option<Arc<super::spi_slave::SpiSlave>>>,
    /// The burst so far: each frame in (MOSI) and out (MISO).
    burst: Mutex<Vec<(u8, u8)>>,
    bursts: Mutex<Vec<(Vec<u8>, Vec<u8>)>>,
}

impl fmt::Debug for SpiSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BleSpi")
    }
}

impl rsemu_bus::spi::SpiSlave for SpiSide {
    fn format(&self) -> rsemu_bus::spi::Format {
        rsemu_bus::spi::Format::DEFAULT
    }

    fn select(&self, selected: bool) {
        if !selected {
            let slave = self.slave.lock().clone();
            if let Some(slave) = slave {
                slave.end_burst();
            }
            let b = core::mem::take(&mut *self.burst.lock());
            if !b.is_empty() {
                let mut all = self.bursts.lock();
                if all.len() < LOG_MAX {
                    all.push(b.into_iter().unzip());
                }
            }
        }
    }

    fn transfer(&self, mosi: u32) -> u32 {
        let slave = self.slave.lock().clone();
        let miso = slave.map_or(0, |s| s.exchange(mosi as u8));
        self.burst.lock().push((mosi as u8, miso));
        u32::from(miso)
    }

    fn peek(&self) -> u32 {
        0
    }
}

/// The nRF52's machine: rsemu's `nrf52832` with the stand-in for the
/// bootloader's hand-over and the pins' bridge.
const NRF: &str = "nrf52832";
/// Its flash: 512 KiB; slot 0 at `0xE000` (from the image: its link base).
const NRF_FLASH: usize = 512 << 10;
const SLOT0: usize = 0xe000;
/// The wiring on the nRF52's side (`machines/trezor-t3w1-ble.board`).
const NRF_FRAGMENT: &str = include_str!("../../../machines/trezor-t3w1-ble.board");

/// The application running on its nRF52, and the bridge to the U5's board.
pub(crate) struct Radio {
    machine: Machine,
    port: Arc<CharPort>,
    pins: Arc<Pins>,
    spi: Arc<SpiSide>,
    #[cfg_attr(not(feature = "std"), allow(dead_code))]
    cpu: Option<Arc<rsemu_cpu_arm::v7m::ArmV7m>>,
    /// Its virtual time is the U5's minus this.
    offset: u64,
    /// Whether it runs (its reset released into the application).
    running: bool,
    /// The [`Ble::mode`] start count it last followed.
    boots: u64,
    /// The levels last sent each way, to send only changes.
    sent_in: u32,
    sent_out: Option<u32>,
    /// What was fed to its UARTE port, newest last, for a snapshot of what
    /// it has not read yet.
    fed: VecDeque<u8>,
}

impl fmt::Debug for Radio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Radio")
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

fn rs(e: rsemu_core::Error) -> Error {
    Error::Emulator(alloc::format!("{e}"))
}

impl Radio {
    /// Build the nRF52 with `image` (the MCUboot image a firmware carries,
    /// from its header on) in slot 0.
    pub fn build(image: &[u8], seed: Option<u64>, engine: crate::wallet::Engine) -> Result<Radio> {
        let cat = crate::emu::catalog().map_err(rs)?;
        let entry = cat.machine(NRF).ok_or(Error::Unimplemented(
            "the nRF52832 machine is not compiled into rsemu",
        ))?;
        if SLOT0 + image.len() > NRF_FLASH {
            return Err(Error::BadImage(
                "the BLE image does not fit the nRF52's slot 0",
            ));
        }
        let hdr = usize::from(u16::from_le_bytes([image[8], image[9]]));
        // The flash: the image in slot 0, and, where the bootloader would
        // be, a copy of its vector table: the stand-in for MCUboot's
        // hand-over (it jumps to the image's reset vector with its stack;
        // the application sets VTOR itself [?]).
        let mut flash = vec![0xffu8; NRF_FLASH];
        flash[SLOT0..SLOT0 + image.len()].copy_from_slice(image);
        let vectors = SLOT0 + hdr;
        let table = flash[vectors..vectors + 0x200].to_vec();
        flash[..0x200].copy_from_slice(&table);
        // STOP-GAP (rsemu#252): the Cortex-M ROM
        // table's peripheral ID words, which Nordic's MDK reads to tell the
        // part when FICR's 0x10000130 reads erased (as rsemu's `nrf.ficr`
        // has it): PID0 = 0x06, the nRF52832.
        let mut romtable = vec![0u8; 4096];
        romtable[0xfe0] = 0x06;

        let source =
            crate::board::compose_with(entry.source, &[], "trezor-t3w1-ble", NRF_FRAGMENT)?;
        let mut registry = cat.registry().clone();
        let mut bindings = cat.bindings().clone();
        let mut classes = cat.classes().clone();
        let cores: Arc<rsemu_core::Captured<rsemu_cpu_arm::v7m::ArmV7m>> =
            Arc::new(rsemu_core::Captured::new());
        let kept_core = Arc::clone(&cores);
        bindings.replace("cpu.arm.v7m", move |props| {
            let cpu = Arc::new(crate::board::cortex_m(props, engine)?);
            kept_core.push(&cpu);
            Ok(cpu)
        });
        registry.add(&PINS).map_err(rs)?;
        let mut schema = ClassSchema::new(PINS_CLASS);
        for n in 0..32 {
            schema = schema
                .port(alloc::format!("p0_{n}"), PortDir::In)
                .port(alloc::format!("in0_{n}"), PortDir::Out);
        }
        classes.insert(schema);
        let pins: Arc<rsemu_core::Captured<Pins>> = Arc::new(rsemu_core::Captured::new());
        let kept = Arc::clone(&pins);
        bindings
            .bind(PINS_CLASS, move |_| {
                let p = Arc::new(Pins {
                    levels: Mutex::with_rank(LockRank::DEVICE, 0),
                    edges: Mutex::with_rank(LockRank::LEAF, Vec::new()),
                    sources: Mutex::with_rank(LockRank::DEVICE, (0..32).map(|_| None).collect()),
                });
                kept.push(&p);
                Ok(Arc::new(PinsDevice(p)))
            })
            .map_err(rs)?;
        let mut options = BuildOptions::new()
            .with_classes(classes)
            .with_bindings(bindings)
            .with_includes(cat.includes());
        if let Some(s) = seed {
            options
                .resolve
                .params
                .push((String::from("seed"), alloc::format!("{s}")));
        }
        options.realize.media.insert("firmware", flash);
        options.realize.media.insert("romtable", romtable);
        let port = rsemu_core::host::chardev::ports::open(&options.realize.hosts, "console")
            .map_err(rs)?;
        let spi = Arc::new(SpiSide {
            slave: Mutex::with_rank(LockRank::DEVICE, None),
            burst: Mutex::with_rank(LockRank::LEAF, Vec::new()),
            bursts: Mutex::with_rank(LockRank::LEAF, Vec::new()),
        });
        rsemu_bus::spi::buses::open(&options.realize.hosts, "spi0")
            .and_then(|b| b.attach(rsemu_bus::spi::ChipSelect(0), Arc::clone(&spi) as _))
            .map_err(rs)?;
        let machine = rsemu_core::machine::build(NRF, &source, &registry, &options).map_err(rs)?;
        let pins = pins
            .last()
            .ok_or(Error::Unimplemented("the nRF52 board has no pins bridge"))?;
        Ok(Radio {
            machine,
            port,
            pins,
            spi,
            cpu: cores.last(),
            offset: 0,
            running: false,
            boots: 0,
            sent_in: 0,
            sent_out: None,
            fed: VecDeque::new(),
        })
    }

    /// Meet the U5's board at its virtual time `now` (ns): follow the
    /// part's reset, hand over what each side sent, and run the
    /// application up to `now`.
    pub fn sync(&mut self, ble: &Ble, now: u64) -> Result<()> {
        let (mode, boots) = ble.mode();
        if mode == Mode::App && (!self.running || boots != self.boots) {
            // Out of reset into its application: a power-on of the nRF52
            // (its RAM is lost while the U5 holds it in reset).
            self.machine.reset(ResetKind::Cold);
            self.port.clear();
            self.fed.clear();
            self.offset = now.saturating_sub(self.machine.now().as_nanos());
            self.running = true;
            self.boots = boots;
            // Its inputs as the U5 holds them now.
            let inputs = ble.inputs();
            ble.take_edges();
            let sources = self.pins.sources.lock();
            for (n, src) in sources.iter().enumerate() {
                if let Some(src) = src {
                    src.set(Level::from_bool(inputs & (1 << n) != 0));
                }
            }
            drop(sources);
            self.pins.edges.lock().clear();
            self.sent_in = inputs;
            self.sent_out = None;
        } else if mode != Mode::App && self.running {
            self.running = false;
            for n in 0..32 {
                ble.drive(n, None);
            }
            self.sent_out = None;
        }
        if !self.running {
            return Ok(());
        }
        // The U5's side, into the nRF52.
        let bytes = ble.take_for_app();
        if !bytes.is_empty() {
            let took = self.port.feed(&bytes);
            self.fed.extend(&bytes[..took]);
            let excess = self.fed.len().saturating_sub(4096);
            self.fed.drain(..excess);
        }
        // Every change, in order, so a pulse shorter than a quantum is
        // still one.
        let edges = ble.take_edges();
        if !edges.is_empty() {
            let sources = self.pins.sources.lock();
            for (n, high) in edges {
                if let Some(Some(src)) = sources.get(usize::from(n)) {
                    src.set(Level::from_bool(high));
                }
            }
            self.sent_in = ble.inputs();
        }
        let target = now.saturating_sub(self.offset);
        if target > self.machine.now().as_nanos() {
            self.machine
                .run_until(GlobalTime::from_nanos(target))
                .map_err(rs)?;
        }
        // The nRF52's side, into the U5.
        let out = self.port.drain();
        if !out.is_empty() {
            ble.app_sent(&out);
            ble.pump();
        }
        let edges = core::mem::take(&mut *self.pins.edges.lock());
        let levels = *self.pins.levels.lock();
        if self.sent_out.is_none() {
            for n in 0..32 {
                ble.drive(n, Some(levels & (1 << n) != 0));
            }
        } else {
            for (n, high) in edges {
                ble.drive(u32::from(n), Some(high));
            }
        }
        self.sent_out = Some(levels);
        Ok(())
    }

    /// The application core's PC, for the diagnostics.
    #[cfg(feature = "std")]
    pub fn pc(&self) -> u32 {
        self.cpu.as_ref().map_or(0, |c| c.regs().r[15])
    }

    /// The application's pin levels (bit N for P0.N), for the diagnostics.
    #[cfg(feature = "std")]
    pub fn levels(&self) -> u32 {
        *self.pins.levels.lock()
    }

    /// Put the U5's SPI1 at the other end of the application's SPIM0.
    pub fn set_slave(&self, slave: Option<Arc<super::spi_slave::SpiSlave>>) {
        *self.spi.slave.lock() = slave;
    }

    /// The SPI bursts the application sent since the last call.
    #[cfg(feature = "std")]
    pub fn take_spi(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        core::mem::take(&mut *self.spi.bursts.lock())
    }

    /// Whether the application runs.
    #[cfg(feature = "std")]
    pub fn running(&self) -> bool {
        self.running
    }

    /// The nRF52's machine, for a debugger read.
    #[cfg(feature = "std")]
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Everything a snapshot of the board needs from this side.
    pub fn save(&self, w: &mut crate::wallet::state::Writer) -> Result<()> {
        w.bytes(&self.machine.save().map_err(rs)?);
        w.u64(self.offset);
        w.bool(self.running);
        w.u64(self.boots);
        w.u64(u64::from(self.sent_in));
        w.u64(self.sent_out.map_or(u64::MAX, u64::from));
        let pending = self.port.pending_input().min(self.fed.len());
        let unread: Vec<u8> = self
            .fed
            .iter()
            .skip(self.fed.len() - pending)
            .copied()
            .collect();
        w.bytes(&unread);
        Ok(())
    }

    /// Load what [`Radio::save`] wrote.
    pub fn load(&mut self, r: &mut crate::wallet::state::Reader<'_>) -> Result<()> {
        let snap = r.bytes()?.to_vec();
        self.machine.load(&snap).map_err(rs)?;
        self.offset = r.u64()?;
        self.running = r.bool()?;
        self.boots = r.u64()?;
        self.sent_in = r.u64()? as u32;
        let out = r.u64()?;
        self.sent_out = (out != u64::MAX).then_some(out as u32);
        let unread = r.bytes()?.to_vec();
        self.port.clear();
        self.port.feed(&unread);
        self.fed = unread.into_iter().collect();
        Ok(())
    }
}

/// The slot-0 image a Safe 7 firmware carries for its BLE part: an MCUboot
/// image (`3D B8 F3 96` at its start) whose header names its version and
/// whose TLVs carry its SHA-256 (type `0x10`). `(offset in the firmware,
/// length with its TLVs, version as MCUmgr prints it, hash)`.
pub fn carried_image(fw: &[u8]) -> Option<(usize, usize, String, [u8; 32])> {
    const MAGIC: [u8; 4] = 0x96f3_b83du32.to_le_bytes();
    let at = fw.windows(4).position(|w| w == MAGIC)?;
    let img = &fw[at..];
    let u16_at = |o: usize| Some(u16::from_le_bytes(img.get(o..o + 2)?.try_into().ok()?));
    let u32_at = |o: usize| Some(u32::from_le_bytes(img.get(o..o + 4)?.try_into().ok()?));
    let hdr = usize::from(u16_at(8)?);
    let protected = usize::from(u16_at(10)?);
    let size = u32_at(12)? as usize;
    let (major, minor, rev, build) = (*img.get(20)?, *img.get(21)?, u16_at(22)?, u32_at(24)?);
    let version = if build == 0 {
        alloc::format!("{major}.{minor}.{rev}")
    } else {
        alloc::format!("{major}.{minor}.{rev}.{build}")
    };
    // The TLV areas: the protected one (0x6908) when there is one, then
    // the other (0x6907), each a 4-byte header and (type, 0, len) entries.
    let t = hdr + size + protected;
    if u16_at(t)? != 0x6907 {
        return None;
    }
    let end = t + usize::from(u16_at(t + 2)?);
    let mut p = t + 4;
    while p + 4 <= end {
        let (ty, len) = (*img.get(p)?, usize::from(u16_at(p + 2)?));
        if ty == 0x10 && len == 32 {
            let hash = img.get(p + 4..p + 36)?.try_into().ok()?;
            return Some((at, end, version, hash));
        }
        p += 4 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_firmware_request_decodes_and_its_crc_checks() {
        // What firmware 2.13.1 sends (docs/wallets/trezor.md, *Safe 7*).
        let line = b"\x06\x09AAsAAAABAAEAAKCG/g==";
        let raw = base64_decode(&line[2..]).unwrap();
        assert_eq!(raw, [0, 0x0b, 0, 0, 0, 1, 0, 1, 0, 0, 0xa0, 0x86, 0xfe]);
        assert_eq!(crc16(&raw[2..11]), 0x86fe);
        assert_eq!(frame(&raw[2..11]), [&line[..], b"\n"].concat());
    }

    #[test]
    fn the_bootloader_answers_the_image_state() {
        let mut s = State::new(String::from("1.0.2"), vec![0xab; 32]);
        s.mode = Mode::Bootloader;
        s.take(b"\x06\x09AAsAAAABAAEAAKCG/g==\n");
        let tx: Vec<u8> = s.tx.iter().copied().collect();
        assert_eq!(&tx[..2], &START);
        assert_eq!(tx.last(), Some(&b'\n'));
        // Decode what was sent: a read response in the image group.
        let mut raw = Vec::new();
        for l in tx.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
            raw.extend(base64_decode(&l[2..]).unwrap());
        }
        let len = usize::from(u16::from_be_bytes([raw[0], raw[1]]));
        assert_eq!(raw.len(), 2 + len);
        let pkt = &raw[2..raw.len() - 2];
        assert_eq!(crc16(pkt), u16::from_be_bytes([raw[len], raw[len + 1]]));
        assert_eq!(&pkt[..2], &[OP_READ_RSP, 0]);
        assert_eq!(&pkt[4..8], &[0, 1, 0, 0]);
        assert_eq!(pkt[8], 0xa2);
        let body = &pkt[8..];
        assert!(body.windows(5).any(|w| w == b"1.0.2"));
        assert!(body.windows(32).any(|w| w == [0xab; 32]));
        // In its application, the same bytes go to the application.
        let mut s = State::new(String::from("1.0.2"), vec![0xab; 32]);
        s.take(b"\x01\x02");
        assert!(s.tx.is_empty());
        assert_eq!(s.to_app, [1, 2]);
    }

    #[test]
    fn base64_round_trips() {
        for n in 0..10 {
            let b: Vec<u8> = (0..n).map(|i: u32| (i * 37 + 1) as u8).collect();
            assert_eq!(base64_decode(&base64_encode(&b)).unwrap(), b);
        }
    }

    #[test]
    fn the_carried_image_is_found_by_its_header() {
        let mut fw = vec![0u8; 64];
        let mut img = Vec::new();
        img.extend_from_slice(&0x96f3_b83du32.to_le_bytes());
        img.extend_from_slice(&0u32.to_le_bytes());
        img.extend_from_slice(&0x20u16.to_le_bytes()); // header size
        img.extend_from_slice(&8u16.to_le_bytes()); // protected TLVs
        img.extend_from_slice(&4u32.to_le_bytes()); // image size
        img.extend_from_slice(&0u32.to_le_bytes()); // flags
        img.extend_from_slice(&[1, 0, 2, 0, 0, 0, 0, 0]);
        img.resize(0x20 + 4, 0);
        img.extend_from_slice(&[0x08, 0x69, 8, 0, 0xa2, 0, 0, 0]);
        img.extend_from_slice(&[0x07, 0x69, 40, 0, 0x10, 0, 32, 0]);
        img.extend_from_slice(&[0x5a; 32]);
        fw.extend_from_slice(&img);
        assert_eq!(
            carried_image(&fw),
            Some((64, img.len(), String::from("1.0.2"), [0x5a; 32]))
        );
    }
}
