//! **Stop-gaps for rsemu#317 and rsemu#318**: the ESP32-S3 AES and SHA
//! accelerators' DMA modes, in front of rsemu's `esp32.aes` and `esp32.sha`,
//! which do only their Typical modes.
//!
//! ESP-IDF's hardware AES and SHA on the S3 (`mbedtls/port/aes/dma/`,
//! `mbedtls/port/sha/core/`; ESP-IDF v5.5, Apache-2.0, read as data) run
//! through the accelerators' DMA modes, the AES for every operation (a
//! single ECB block included), the SHA for every whole block of an update.
//! rsemu-dev-esp32 0.2.3 stores the DMA registers and starts nothing: an AES
//! operation then waits for `AES_STATE` to read 2 for ever, and a SHA
//! returns at once with `SHA_H` unchanged, a wrong digest. A Jade Plus or
//! Core production build hits both at boot: its NVS is encrypted (XTS-AES
//! through mbedTLS, keys in an encrypted partition), and it hashes its
//! attestation record.
//!
//! Each region here is mapped where the accelerator is and passes every
//! access through to rsemu's registers, except what starts a DMA
//! operation, which it runs at once through rsemu's GDMA seam
//! ([`GdmaLink::pull`], [`GdmaLink::push`]):
//!
//! * **DMA-AES** (ESP32-S3 TRM v1.8 §19.5): a trigger with
//!   `AES_DMA_ENABLE` set runs `AES_BLOCK_NUM` blocks through the block mode
//!   of `AES_BLOCK_MODE` (Table 19.5-1: ECB, CBC, OFB, CTR with the 32- or
//!   128-bit increment of `AES_INC_SEL`, CFB8, CFB128) under AES-128 or
//!   AES-256 as `AES_MODE` says, input pulled from the transmit channel
//!   connected to the AES (peripheral 6), output pushed to its receive
//!   channel with an end of frame, `AES_IV_MEM` left holding the next
//!   chaining value (§19.5.2), the interrupt raised if `AES_INT_ENA` (ESP-IDF
//!   waits for it above 2000 bytes; `AES_INT_CLEAR` lowers it). `AES_STATE`
//!   then reads 2 until `AES_DMA_EXIT` (`hal/aes_hal.c`). GCM is not an S3
//!   mode and starts nothing.
//! * **DMA-SHA** (§18.4.2.2): `SHA_DMA_START` or `SHA_DMA_CONTINUE` takes
//!   `SHA_DMA_BLOCK_NUM` blocks (64 bytes for SHA-1/224/256, 128 for the
//!   SHA-512 family) from the transmit channel connected to the SHA
//!   (peripheral 7) and folds each into `SHA_H` with `esp32.sha`'s own
//!   Typical-mode `START` (the first block of a `SHA_DMA_START`) or
//!   `CONTINUE`: the compression is rsemu's, only the feeding is here. The
//!   SHA interrupt is not raised (ESP-IDF polls `SHA_BUSY`).
//!
//! Time does not pass, as in rsemu's Typical modes.
//!
//! Delete this file when rsemu#317 and rsemu#318 are fixed in a released
//! `rsemu-dev-esp32`.

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use purecrypto::cipher::{Aes128, Aes256, BlockCipher};
use rsemu_core::Captured;
use rsemu_core::device::{Device, DeviceClass, PropertySpec, RealizeCtx, ResetKind};
use rsemu_core::error::BusError;
use rsemu_core::machine::validate::{ClassSchema, ClassTable, PortDir, PropSchema};
use rsemu_core::machine::{Bindings, Instance};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::space::{
    AccessConstraints, MemAttrs, MemOps, MemResult, Region, RegionKind, RegionRef,
};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::value::{Endian, Width};
use rsemu_core::wire::{Level, WireSource};
use rsemu_dev_esp32::gdma::{self, GdmaLink, Peripheral};

use crate::board::Edit;

/// The class names a machine description writes.
pub(crate) const AES_CLASS: &str = "wltemu.esp32s3-aes-dma";
pub(crate) const SHA_CLASS: &str = "wltemu.esp32s3-sha-dma";

/// The edits to rsemu's `esp32s3` machine that put these parts where `aes`
/// and `sha` are mapped, the AES interrupt from its part.
pub(crate) const EDITS: [Edit; 3] = [
    Edit {
        find: "  map mem 0x6003a000 size 4K        = aes\n",
        replace: "  # Stop-gap for rsemu#317: DMA-AES (src/wallet/esp32fix/s3dma.rs).\n  \
                  object aesdma \"wltemu.esp32s3-aes-dma\" { }\n  \
                  map mem 0x6003a000 size 4K        = aesdma\n",
        why: "the AES's registers behind the DMA-AES stop-gap (rsemu#317)",
    },
    Edit {
        find: "  wire aes.irq         -> intmatrix.src77\n",
        replace: "  wire aesdma.irq      -> intmatrix.src77\n",
        why: "the AES interrupt from the DMA-AES stop-gap (rsemu#317)",
    },
    Edit {
        find: "  map mem 0x6003b000 size 4K        = sha\n",
        replace: "  # Stop-gap for rsemu#318: DMA-SHA (src/wallet/esp32fix/s3dma.rs).\n  \
                  object shadma \"wltemu.esp32s3-sha-dma\" { }\n  \
                  map mem 0x6003b000 size 4K        = shadma\n",
        why: "the SHA's registers behind the DMA-SHA stop-gap (rsemu#318)",
    },
];

/// The snapshot chunk version (nothing is saved: an operation starts and
/// ends inside one register write; `AES_STATE`'s "done" is not kept).
const STATE_VERSION: u32 = 1;

/// The register window (as the machine maps each).
const SIZE: u64 = 0x1000;

/// The S3's AES registers (TRM v1.8 §19.7; ESP-IDF
/// `soc/esp32s3/include/soc/hwcrypto_reg.h`).
const KEY: u64 = 0x00;
const MODE: u64 = 0x40;
const TRIGGER: u64 = 0x48;
const STATE: u64 = 0x4c;
const IV: u64 = 0x50;
const DMA_ENABLE: u64 = 0x90;
const BLOCK_MODE: u64 = 0x94;
const BLOCK_NUM: u64 = 0x98;
const INC_SEL: u64 = 0x9c;
const INT_CLEAR: u64 = 0xac;
const INT_ENA: u64 = 0xb0;
const DMA_EXIT: u64 = 0xb8;

/// `AES_STATE` after a DMA-AES operation: done.
const STATE_DONE: u32 = 2;

/// The S3's SHA registers (TRM v1.8 §18.5; `hwcrypto_reg.h`).
const SHA_MODE: u64 = 0x00;
const SHA_DMA_BLOCK_NUM: u64 = 0x0c;
const SHA_START: u64 = 0x10;
const SHA_CONTINUE: u64 = 0x14;
const SHA_DMA_START: u64 = 0x1c;
const SHA_DMA_CONTINUE: u64 = 0x20;
const SHA_M: u64 = 0x80;

/// Which accelerator a shim fronts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Aes,
    Sha,
}

/// The registers in front of `esp32.aes`'s or `esp32.sha`'s.
pub(crate) struct Shim {
    kind: Kind,
    inner: Mutex<Option<Arc<dyn MemOps>>>,
    link: Arc<GdmaLink>,
    /// `AES_STATE` while a DMA-AES operation is done and not exited.
    done: Mutex<bool>,
    irq: Mutex<Option<WireSource>>,
}

impl fmt::Debug for Shim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Esp32s3CryptoDma")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl Shim {
    fn inner(&self) -> Option<Arc<dyn MemOps>> {
        self.inner.lock().clone()
    }

    /// The accelerator this fronts, by its machine path (`aes`, `sha`).
    pub(crate) fn target(&self) -> &'static str {
        match self.kind {
            Kind::Aes => "aes",
            Kind::Sha => "sha",
        }
    }

    /// Point the shim at its accelerator's register block (the `regs`
    /// region of the device at `path`).
    pub(crate) fn attach(&self, machine: &rsemu_core::machine::Machine, path: &str) -> bool {
        let Some(region) = machine.device(path).and_then(|d| d.device().region("regs")) else {
            return false;
        };
        let RegionKind::Io(ops) = region.kind() else {
            return false;
        };
        *self.inner.lock() = Some(Arc::clone(ops));
        true
    }

    fn drive_irq(&self, high: bool) {
        let source = self.irq.lock().clone();
        if let Some(s) = source {
            s.set(if high { Level::High } else { Level::Low });
        }
    }

    /// Pull `want` bytes from the transmit list connected to `peri`, padded
    /// with zeros if it runs dry.
    fn pull(&self, peri: Peripheral, want: usize) -> Vec<u8> {
        let mut data = Vec::with_capacity(want);
        while data.len() < want {
            let chunk = self.link.pull(peri, want - data.len());
            let short = chunk.data.is_empty();
            data.extend_from_slice(&chunk.data);
            if short {
                break;
            }
        }
        data.resize(want, 0);
        data
    }

    /// One DMA-AES operation, start to end.
    fn run_aes(&self, ops: &Arc<dyn MemOps>, attrs: MemAttrs) -> MemResult {
        let word = |off: u64| -> Result<u32, BusError> {
            let mut b = [0u8; 4];
            ops.read(off, &mut b, MemAttrs::DEBUG)?;
            Ok(u32::from_le_bytes(b))
        };
        let bytes = |off: u64, n: usize| -> Result<Vec<u8>, BusError> {
            let mut v = Vec::with_capacity(n);
            for i in 0..n / 4 {
                v.extend_from_slice(&word(off + 4 * i as u64)?.to_le_bytes());
            }
            Ok(v)
        };
        let mode = word(MODE)?;
        let block_mode = word(BLOCK_MODE)? & 7;
        let blocks = word(BLOCK_NUM)? as usize;
        let inc128 = word(INC_SEL)? & 1 != 0;
        let key = bytes(KEY, 32)?;
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&bytes(IV, 16)?);
        let Some(cipher) = Cipher::new(mode, &key) else {
            return Ok(());
        };
        if block_mode > 5 {
            return Ok(());
        }
        let mut data = self.pull(Peripheral::AES, blocks * 16);
        let decrypt = mode & 4 != 0;
        crypt(&cipher, block_mode, decrypt, inc128, &mut iv, &mut data);
        // The next chaining value, as the part leaves it in AES_IV_MEM (a
        // write as the guest's own: the block refuses a debugger's).
        for (i, w) in iv.as_chunks::<4>().0.iter().enumerate() {
            ops.write(IV + 4 * i as u64, w, attrs)?;
        }
        self.link.push(Peripheral::AES, &data, true);
        *self.done.lock() = true;
        if word(INT_ENA)? & 1 != 0 {
            self.drive_irq(true);
        }
        Ok(())
    }

    /// One DMA-SHA run: `first` for `SHA_DMA_START`.
    fn run_sha(&self, ops: &Arc<dyn MemOps>, attrs: MemAttrs, first: bool) -> MemResult {
        let word = |off: u64| -> Result<u32, BusError> {
            let mut b = [0u8; 4];
            ops.read(off, &mut b, MemAttrs::DEBUG)?;
            Ok(u32::from_le_bytes(b))
        };
        // TRM Table 18.3-2: modes 0-2 (SHA-1, -224, -256) hash 512-bit
        // blocks, 3-7 (the SHA-512 family) 1024-bit ones.
        let block = if word(SHA_MODE)? & 7 <= 2 { 64 } else { 128 };
        let blocks = word(SHA_DMA_BLOCK_NUM)? as usize;
        let data = self.pull(Peripheral::SHA, blocks * block);
        for (n, b) in data.chunks_exact(block).enumerate() {
            for (i, w) in b.as_chunks::<4>().0.iter().enumerate() {
                ops.write(SHA_M + 4 * i as u64, w, attrs)?;
            }
            let go = if first && n == 0 {
                SHA_START
            } else {
                SHA_CONTINUE
            };
            ops.write(go, &1u32.to_le_bytes(), attrs)?;
        }
        Ok(())
    }
}

/// AES-128 or AES-256, as `AES_MODE` bits 1:0 say (0 and 2; the S3 has no
/// AES-192, TRM Table 19.3-2).
enum Cipher {
    A128(Aes128),
    A256(Aes256),
}

impl Cipher {
    fn new(mode: u32, key: &[u8]) -> Option<Cipher> {
        match mode & 3 {
            0 => {
                let mut k = [0u8; 16];
                k.copy_from_slice(&key[..16]);
                Some(Cipher::A128(Aes128::new(&k)))
            }
            2 => {
                let mut k = [0u8; 32];
                k.copy_from_slice(&key[..32]);
                Some(Cipher::A256(Aes256::new(&k)))
            }
            _ => None,
        }
    }

    fn encrypt(&self, b: &mut [u8; 16]) {
        match self {
            Cipher::A128(c) => c.encrypt_block(b),
            Cipher::A256(c) => c.encrypt_block(b),
        }
    }

    fn decrypt(&self, b: &mut [u8; 16]) {
        match self {
            Cipher::A128(c) => c.decrypt_block(b),
            Cipher::A256(c) => c.decrypt_block(b),
        }
    }
}

/// `data` (whole blocks) through block mode `block_mode` (TRM Table
/// 19.5-1: 0 ECB, 1 CBC, 2 OFB, 3 CTR, 4 CFB8, 5 CFB128), `iv` updated to
/// the next chaining value (CBC, CFB: the last ciphertext; OFB: the last
/// output block of the cipher; CTR: the next counter; ECB: untouched).
fn crypt(
    cipher: &Cipher,
    block_mode: u32,
    decrypt: bool,
    inc128: bool,
    iv: &mut [u8; 16],
    data: &mut [u8],
) {
    let xor = |a: &mut [u8], b: &[u8]| a.iter_mut().zip(b).for_each(|(x, y)| *x ^= y);
    match block_mode {
        // ECB
        0 => {
            for blk in data.as_chunks_mut::<16>().0 {
                if decrypt {
                    cipher.decrypt(blk);
                } else {
                    cipher.encrypt(blk);
                }
            }
        }
        // CBC
        1 => {
            for blk in data.as_chunks_mut::<16>().0 {
                if decrypt {
                    let c = *blk;
                    cipher.decrypt(blk);
                    xor(blk, iv);
                    *iv = c;
                } else {
                    xor(blk, iv);
                    cipher.encrypt(blk);
                    *iv = *blk;
                }
            }
        }
        // OFB
        2 => {
            for b in data.as_chunks_mut::<16>().0 {
                cipher.encrypt(iv);
                xor(b, iv);
            }
        }
        // CTR
        3 => {
            for b in data.as_chunks_mut::<16>().0 {
                let mut ks = *iv;
                cipher.encrypt(&mut ks);
                xor(b, &ks);
                let n = if inc128 { 16 } else { 4 };
                for byte in iv[16 - n..].iter_mut().rev() {
                    *byte = byte.wrapping_add(1);
                    if *byte != 0 {
                        break;
                    }
                }
            }
        }
        // CFB8
        4 => {
            for byte in data.iter_mut() {
                let mut ks = *iv;
                cipher.encrypt(&mut ks);
                let c = if decrypt { *byte } else { *byte ^ ks[0] };
                *byte ^= ks[0];
                iv.copy_within(1.., 0);
                iv[15] = c;
            }
        }
        // CFB128
        _ => {
            for b in data.as_chunks_mut::<16>().0 {
                let mut ks = *iv;
                cipher.encrypt(&mut ks);
                let c = *b;
                xor(b, &ks);
                *iv = if decrypt { c } else { *b };
            }
        }
    }
}

impl MemOps for Shim {
    fn read(&self, offset: u64, dst: &mut [u8], attrs: MemAttrs) -> MemResult {
        let Some(ops) = self.inner() else {
            return Err(BusError::BadAccess);
        };
        if self.kind == Kind::Aes && offset == STATE && dst.len() == 4 && *self.done.lock() {
            dst.copy_from_slice(&STATE_DONE.to_le_bytes());
            return Ok(());
        }
        ops.read(offset, dst, attrs)
    }

    fn write(&self, offset: u64, src: &[u8], attrs: MemAttrs) -> MemResult {
        let Some(ops) = self.inner() else {
            return Err(BusError::BadAccess);
        };
        if !attrs.debug && src.len() == 4 {
            let value = u32::from_le_bytes([src[0], src[1], src[2], src[3]]);
            match (self.kind, offset) {
                (Kind::Aes, TRIGGER) if value & 1 != 0 => {
                    let mut b = [0u8; 4];
                    ops.read(DMA_ENABLE, &mut b, MemAttrs::DEBUG)?;
                    if u32::from_le_bytes(b) & 1 != 0 {
                        return self.run_aes(&ops, attrs);
                    }
                }
                (Kind::Aes, DMA_EXIT) => *self.done.lock() = false,
                (Kind::Aes, INT_CLEAR) if value & 1 != 0 => self.drive_irq(false),
                (Kind::Sha, SHA_DMA_START) if value & 1 != 0 => {
                    return self.run_sha(&ops, attrs, true);
                }
                (Kind::Sha, SHA_DMA_CONTINUE) if value & 1 != 0 => {
                    return self.run_sha(&ops, attrs, false);
                }
                _ => {}
            }
        }
        ops.write(offset, src, attrs)
    }

    fn constraints(&self) -> AccessConstraints {
        AccessConstraints::word(Width::U32, Endian::Little).with_widths(Width::U8, Width::U32)
    }
}

/// The device the machine holds.
#[derive(Debug)]
struct Part {
    shim: Arc<Shim>,
    region: RegionRef,
}

impl Part {
    fn new(kind: Kind, props: &Props) -> rsemu_core::Result<Part> {
        let mut r = props.reader();
        let link: alloc::string::String =
            r.or("link", alloc::string::String::from(gdma::DEFAULT_LINK))?;
        r.finish()?;
        let shim = Arc::new(Shim {
            kind,
            inner: Mutex::with_rank(LockRank::LEAF, None),
            link: gdma::attach(props, &link)?,
            done: Mutex::with_rank(LockRank::LEAF, false),
            irq: Mutex::with_rank(LockRank::WIRE, None),
        });
        let region = Arc::new(Region::io(
            match kind {
                Kind::Aes => "aes-dma",
                Kind::Sha => "sha-dma",
            },
            SIZE,
            Arc::clone(&shim) as Arc<dyn MemOps>,
        ));
        Ok(Part { shim, region })
    }
}

const PROPS: &[PropertySpec] = &[PropertySpec {
    name: "link",
    kind: ValueKind::Str,
    required: false,
    summary: "the GDMA link the accelerator's channels are on (default \"gdma\")",
}];

static AES_DEVICE: DeviceClass = DeviceClass {
    name: AES_CLASS,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#317: the ESP32-S3 AES accelerator's DMA-AES mode, in front of esp32.aes",
    properties: PROPS,
    construct: |props| Ok(Box::new(Part::new(Kind::Aes, props)?)),
};

static SHA_DEVICE: DeviceClass = DeviceClass {
    name: SHA_CLASS,
    version: STATE_VERSION,
    summary: "stop-gap for rsemu#318: the ESP32-S3 SHA accelerator's DMA-SHA mode, in front of esp32.sha",
    properties: PROPS,
    construct: |props| Ok(Box::new(Part::new(Kind::Sha, props)?)),
};

impl Device for Part {
    fn class(&self) -> &'static DeviceClass {
        match self.shim.kind {
            Kind::Aes => &AES_DEVICE,
            Kind::Sha => &SHA_DEVICE,
        }
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, _kind: ResetKind) {
        *self.shim.done.lock() = false;
        self.shim.drive_irq(false);
    }

    fn region(&self, name: &str) -> Option<RegionRef> {
        matches!(name, "" | "regs").then(|| Arc::clone(&self.region))
    }

    fn connect(&self, port: &str, source: WireSource) -> rsemu_core::Result<()> {
        match port {
            "irq" => {
                *self.shim.irq.lock() = Some(source);
                Ok(())
            }
            _ => Err(rsemu_core::Error::Property(alloc::format!(
                "{}: no port `{port}` (it has `irq`)",
                self.class().name
            ))),
        }
    }
}

impl Instance for Part {}

/// Add both classes to a build; every shim built is kept in `built`, for
/// the board to [`Shim::attach`] once the machine stands.
pub(crate) fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut ClassTable,
    bindings: &mut Bindings,
    built: &Arc<Captured<Shim>>,
) -> rsemu_core::Result<()> {
    for (class, kind) in [(&AES_DEVICE, Kind::Aes), (&SHA_DEVICE, Kind::Sha)] {
        registry.add(class)?;
        classes.insert(
            ClassSchema::new(class.name)
                .region("")
                .region("regs")
                .prop(PropSchema::new("link", ValueKind::Str))
                .port("irq", PortDir::Out),
        );
        let built = Arc::clone(built);
        bindings.bind(class.name, move |props| {
            let part = Part::new(kind, props)?;
            built.push(&part.shim);
            Ok(Arc::new(part))
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aes128() -> Cipher {
        // FIPS 197 Appendix C.1's key.
        Cipher::new(0, &(0u8..32).collect::<Vec<u8>>()).unwrap()
    }

    #[test]
    fn ecb_is_fips197() {
        let mut d: Vec<u8> = (0..16).map(|i| (i * 0x11) as u8).collect();
        let mut iv = [0; 16];
        crypt(&aes128(), 0, false, false, &mut iv, &mut d);
        assert_eq!(
            d,
            [
                0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4,
                0xc5, 0x5a
            ]
        );
        crypt(&aes128(), 0, true, false, &mut iv, &mut d);
        assert_eq!(d, (0..16).map(|i| (i * 0x11) as u8).collect::<Vec<u8>>());
    }

    #[test]
    fn chained_modes_round_trip() {
        let plain: Vec<u8> = (0..64).map(|i| (i * 7 + 3) as u8).collect();
        for mode in 1..=5 {
            let iv0 = [0x5au8; 16];
            let (mut iv, mut d) = (iv0, plain.clone());
            crypt(&aes128(), mode, false, false, &mut iv, &mut d);
            assert_ne!(d, plain, "mode {mode}");
            let iv_after_enc = iv;
            let mut iv = iv0;
            crypt(&aes128(), mode, true, false, &mut iv, &mut d);
            assert_eq!(d, plain, "mode {mode}");
            assert_eq!(iv, iv_after_enc, "mode {mode}: the chaining value");
            // In two halves, carrying the IV: the same as in one go.
            let (mut iv, mut a) = (iv0, plain.clone());
            crypt(&aes128(), mode, false, false, &mut iv, &mut a[..32]);
            crypt(&aes128(), mode, false, false, &mut iv, &mut a[32..]);
            let (mut iv2, mut b) = (iv0, plain.clone());
            crypt(&aes128(), mode, false, false, &mut iv2, &mut b);
            assert_eq!(a, b, "mode {mode}");
        }
    }

    #[test]
    fn ctr_increments_the_low_word() {
        let mut iv = [0u8; 16];
        iv[12..].copy_from_slice(&[0xff; 4]);
        let mut d = [0u8; 16];
        crypt(&aes128(), 3, false, false, &mut iv, &mut d);
        assert_eq!(iv, [0; 16]);
        let mut iv = [0u8; 16];
        iv[12..].copy_from_slice(&[0xff; 4]);
        crypt(&aes128(), 3, false, true, &mut iv, &mut d);
        assert_eq!(iv[11], 1);
    }
}
