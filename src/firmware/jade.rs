//! Blockstream Jade images: what Blockstream publishes, and the flash a Jade
//! boots from.
//!
//! Jade (`Blockstream/Jade`, MIT) is an ESP-IDF application. Blockstream
//! publishes each release per board at `jadefw.blockstream.com/bin/<board>/`
//! (`jade`, `jade1.1`, `jade2.0`, `jade2.0c`; docs/firmware.md, *Jade*), as
//! `<version>_<config>_<size>_fw.bin`: the app image, **zlib-compressed**
//! (RFC 1950), `<size>` its length once inflated. The board's `index.json`
//! lists each file with `cmphash`, the SHA-256 of the compressed file, and
//! `fwhash`, that of the app. Jade's own OTA (`jade_ota.py`, MIT) sends the
//! compressed bytes; the device inflates them into its next OTA slot.
//!
//! The app is an ESP-IDF image (`esp_app_format.h`, Apache-2.0, read as
//! data): magic `0xE9`, the chip id at byte 12 (0 the ESP32, 9 the
//! ESP32-S3), its segments, and the `esp_app_desc_t` at the start of the
//! first one (magic `0xABCD5432`, the version string 16 bytes in). Release
//! images end in a Secure Boot V2 signature block, which nothing here
//! checks: the emulated eFuses enable no secure boot (docs/wallets/jade.md).
//!
//! The board a build is for is in the image as the `BOARD_TYPE` string its
//! version info reports (`JADE`, `JADE_V1.1`, `JADE_V2`, `JADE_V2C`:
//! `main/process/ota_defines.h`), found by its bytes.
//!
//! **The flash.** A Jade's flash holds the bootloader at 0x1000, the
//! partition table at 0x9000 and the app in slot `ota_0`. Blockstream
//! publishes no bootloader (and a release one is built for secure boot), so
//! [`flash`] writes the partition table Jade's build defines
//! (`partitions.csv`, `partitionss3.csv`) and the app in `ota_0`, and leaves
//! 0x1000 erased: rsemu's boot stand-in boots the app directly, as the
//! second-stage bootloader would (docs/wallets/jade.md, *How it boots*).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::{Error, Result};

/// The ESP image magic (`ESP_IMAGE_HEADER_MAGIC`).
pub const ESP_MAGIC: u8 = 0xE9;
/// `esp_app_desc_t`'s magic word (`ESP_APP_DESC_MAGIC_WORD`).
const APP_DESC_MAGIC: u32 = 0xABCD_5432;
/// The most an inflated image may be: the S3 board's 4024 KiB slot.
const APP_MAX: u64 = 4024 << 10;

/// The SoC an image is built for (the image header's `chip_id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// ESP32 (Jade v1, v1.1).
    Esp32,
    /// ESP32-S3 (Jade Plus, Core).
    Esp32S3,
}

/// A Jade image, as [`crate::firmware::identify`] found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadeImage {
    /// The ESP-IDF app image, inflated.
    pub app: Vec<u8>,
    /// Whether the file was the compressed form Blockstream publishes.
    pub compressed: bool,
    /// The chip it is built for.
    pub chip: Chip,
    /// `esp_app_desc_t.version` (`1.0.42`).
    pub version: String,
    /// The `BOARD_TYPE` it reports (`JADE_V1.1`), when found.
    pub board: Option<&'static str>,
    /// The image carries a Secure Boot V2 signature block (magic `0xE7`,
    /// version 2, on the 4 KiB boundary after the image): a release build,
    /// made for a device whose eFuses enable secure boot and flash
    /// encryption (Jade's `configs/production/README.txt`).
    pub signed: bool,
}

/// The board types a Jade build can carry, longest first so a prefix never
/// wins (`JADE_V2` is a prefix of `JADE_V2C`).
const BOARDS: &[&str] = &["JADE_V1.1", "JADE_V2C", "JADE_V2", "JADE"];

/// Recognise a Jade image: the published zlib-compressed file, or the bare
/// ESP-IDF app (`0xE9`, with Jade's app description). `Ok(None)` for
/// anything else.
pub fn parse(bytes: &[u8]) -> Result<Option<JadeImage>> {
    let (app, compressed) = if is_zlib(bytes) {
        match compcol::vec::decompress_to_vec_capped::<compcol::zlib::Zlib>(bytes, APP_MAX) {
            Ok(a) => (a, true),
            Err(_) => return Ok(None),
        }
    } else if bytes.first() == Some(&ESP_MAGIC) {
        (bytes.to_vec(), false)
    } else {
        return Ok(None);
    };
    let Some((chip, version)) = describe(&app) else {
        return Ok(None);
    };
    let board = BOARDS.iter().copied().find(|b| {
        let mut want = Vec::with_capacity(b.len() + 2);
        want.push(0);
        want.extend_from_slice(b.as_bytes());
        want.push(0);
        app.windows(want.len()).any(|w| w == want.as_slice())
    });
    // Only an image that says it is Jade's: a version and a board string.
    if board.is_none() {
        return Ok(None);
    }
    let signed = image_end(&app)
        .map(|end| end.next_multiple_of(0x1000))
        .and_then(|at| app.get(at..at + 4))
        == Some(&[0xE7, 0x02, 0x00, 0x00][..]);
    Ok(Some(JadeImage {
        app,
        compressed,
        chip,
        version,
        board,
        signed,
    }))
}

/// RFC 1950 §2.2: deflate (CM 8), a window of at most 32 KiB, the check
/// bits right, no preset dictionary.
fn is_zlib(b: &[u8]) -> bool {
    let (Some(&cmf), Some(&flg)) = (b.first(), b.get(1)) else {
        return false;
    };
    cmf & 0x0F == 8
        && cmf >> 4 <= 7
        && (u16::from(cmf) << 8 | u16::from(flg)) % 31 == 0
        && flg & 0x20 == 0
}

/// Where an ESP-IDF image ends: its segments, the checksum byte padded to
/// 16, and the SHA-256 when the header says one is appended (byte 23).
fn image_end(app: &[u8]) -> Option<usize> {
    let count = usize::from(*app.get(1)?);
    let mut at = 24usize;
    for _ in 0..count {
        let len = super::le32(app, at + 4)? as usize;
        at = at.checked_add(8 + len)?;
    }
    let mut end = (at + 1).next_multiple_of(16);
    if app.get(23) == Some(&1) {
        end += 32;
    }
    (end <= app.len()).then_some(end)
}

/// The chip and version of an ESP-IDF app image, when it is one.
fn describe(app: &[u8]) -> Option<(Chip, String)> {
    if app.first() != Some(&ESP_MAGIC) || app.len() < 24 + 8 + 48 {
        return None;
    }
    let chip = match super::le16(app, 12)? {
        0 => Chip::Esp32,
        9 => Chip::Esp32S3,
        _ => return None,
    };
    // The first segment's data, after the 24-byte image header and the
    // 8-byte segment header.
    let desc = 24 + 8;
    if super::le32(app, desc)? != APP_DESC_MAGIC {
        return None;
    }
    let raw = app.get(desc + 16..desc + 48)?;
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let version = core::str::from_utf8(&raw[..end]).ok()?;
    Some((chip, String::from(version)))
}

/// One partition-table entry (ESP-IDF `esp_partition_info_t`).
struct Part {
    name: &'static str,
    kind: u8,
    subtype: u8,
    offset: u32,
    size: u32,
    encrypted: bool,
}

/// The partition table's flash offset (`CONFIG_PARTITION_TABLE_OFFSET`):
/// 0x9000 in the ESP32 boards' configurations, ESP-IDF's default 0x8000 in
/// the S3 boards' (which do not set it).
pub fn table_offset(chip: Chip) -> usize {
    match chip {
        Chip::Esp32 => 0x9000,
        Chip::Esp32S3 => 0x8000,
    }
}

/// Jade's partition table for `chip`, offsets laid out as ESP-IDF's
/// `gen_esp32part.py` lays out a CSV with blank offsets (each app slot
/// aligned to 64 KiB, everything else to 4 KiB): `partitions.csv` on the
/// ESP32, `partitionss3.csv` on the S3.
fn table(chip: Chip) -> &'static [Part] {
    const DATA: u8 = 0x01;
    const APP: u8 = 0x00;
    match chip {
        Chip::Esp32 => &[
            Part {
                name: "nvs",
                kind: DATA,
                subtype: 0x02,
                offset: 0xA000,
                size: 0x4000,
                encrypted: false,
            },
            Part {
                name: "otadata",
                kind: DATA,
                subtype: 0x00,
                offset: 0xE000,
                size: 0x2000,
                encrypted: true,
            },
            Part {
                name: "ota_0",
                kind: APP,
                subtype: 0x10,
                offset: 0x10000,
                size: 1984 << 10,
                encrypted: false,
            },
            Part {
                name: "ota_1",
                kind: APP,
                subtype: 0x11,
                offset: 0x200000,
                size: 1984 << 10,
                encrypted: false,
            },
            Part {
                name: "nvs_key",
                kind: DATA,
                subtype: 0x04,
                offset: 0x3F0000,
                size: 0x1000,
                encrypted: true,
            },
        ],
        Chip::Esp32S3 => &[
            Part {
                name: "nvs",
                kind: DATA,
                subtype: 0x02,
                offset: 0xA000,
                size: 0x10000,
                encrypted: false,
            },
            Part {
                name: "otadata",
                kind: DATA,
                subtype: 0x00,
                offset: 0x1A000,
                size: 0x2000,
                encrypted: true,
            },
            Part {
                name: "ota_0",
                kind: APP,
                subtype: 0x10,
                offset: 0x20000,
                size: 4024 << 10,
                encrypted: false,
            },
            Part {
                name: "ota_1",
                kind: APP,
                subtype: 0x11,
                offset: 0x410000,
                size: 4024 << 10,
                encrypted: false,
            },
            Part {
                name: "nvs_key",
                kind: DATA,
                subtype: 0x04,
                offset: 0x7FE000,
                size: 0x1000,
                encrypted: true,
            },
            // `attest, data,,,4K`: a data partition with no subtype is
            // `undefined`, 0x06 (gen_esp32part.py, ESP-IDF v5).
            Part {
                name: "attest",
                kind: DATA,
                subtype: 0x06,
                offset: 0x7FF000,
                size: 0x1000,
                encrypted: false,
            },
        ],
    }
}

/// Where the app slot `ota_0` starts: the app offset rsemu's boot stand-in
/// boots.
pub fn app_offset(chip: Chip) -> usize {
    table(chip)
        .iter()
        .find(|p| p.name == "ota_0")
        .map_or(0x10000, |p| p.offset as usize)
}

/// The partition table as ESP-IDF stores it: 32-byte entries (magic
/// `0x50AA`, type, subtype, offset, size, a 16-byte name, flags), then the
/// MD5 entry (magic `0xEBEB`, 14 bytes of 0xFF, the MD5 of the entries),
/// then 0xFF to the end of its 3 KiB.
pub fn partition_table(chip: Chip) -> Vec<u8> {
    let mut t = Vec::new();
    for p in table(chip) {
        t.extend_from_slice(&[0xAA, 0x50, p.kind, p.subtype]);
        t.extend_from_slice(&p.offset.to_le_bytes());
        t.extend_from_slice(&p.size.to_le_bytes());
        let mut name = [0u8; 16];
        name[..p.name.len()].copy_from_slice(p.name.as_bytes());
        t.extend_from_slice(&name);
        t.extend_from_slice(&u32::from(p.encrypted).to_le_bytes());
    }
    let digest = md5(&t);
    t.extend_from_slice(&[0xEB, 0xEB]);
    t.extend_from_slice(&[0xFF; 14]);
    t.extend_from_slice(&digest);
    t.resize(0xC00, 0xFF);
    t
}

/// The whole flash (`size` bytes) of a Jade that has `img` installed:
/// erased, the partition table (0x9000, or 0x8000 on the S3), the app in `ota_0`. The NVS and
/// OTA data partitions are erased, as on a device whose flash was wiped
/// before the firmware was written: Jade starts as a new device.
pub fn flash(img: &JadeImage, size: usize) -> Result<Vec<u8>> {
    let at = app_offset(img.chip);
    let slot = table(img.chip)
        .iter()
        .find(|p| p.name == "ota_0")
        .map_or(0, |p| p.size as usize);
    if img.app.len() > slot || at + img.app.len() > size {
        return Err(Error::BadImage(
            "the Jade image is larger than its app slot",
        ));
    }
    let mut f = vec![0xFF; size];
    let t = partition_table(img.chip);
    let at_table = table_offset(img.chip);
    f[at_table..at_table + t.len()].copy_from_slice(&t);
    f[at..at + img.app.len()].copy_from_slice(&img.app);
    Ok(f)
}

/// MD5 (RFC 1321), for the partition table's checksum entry: ESP-IDF's
/// bootloader and app check it (`CONFIG_PARTITION_TABLE_MD5`). A checksum
/// of a fixed table, not a security function.
fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    // K[i] = floor(abs(sin(i + 1)) * 2^32), RFC 1321 §3.4.
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    let mut h = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let t = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = t;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, w) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc1321() {
        // RFC 1321 §A.5.
        let hex = |d: [u8; 16]| {
            d.iter()
                .map(|b| alloc::format!("{b:02x}"))
                .collect::<String>()
        };
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(md5(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            )),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    /// A minimal app image with Jade's description and board string.
    fn app(chip: u16, board: &str) -> Vec<u8> {
        let mut a = vec![0u8; 24];
        a[0] = ESP_MAGIC;
        a[12..14].copy_from_slice(&chip.to_le_bytes());
        a.extend_from_slice(&[0; 8]);
        a.extend_from_slice(&APP_DESC_MAGIC.to_le_bytes());
        a.extend_from_slice(&[0; 12]);
        let mut v = [0u8; 32];
        v[..6].copy_from_slice(b"1.0.42");
        a.extend_from_slice(&v);
        a.push(0);
        a.extend_from_slice(board.as_bytes());
        a.push(0);
        a
    }

    #[test]
    fn recognises_a_bare_app() {
        let img = parse(&app(0, "JADE_V1.1")).unwrap().unwrap();
        assert_eq!(img.chip, Chip::Esp32);
        assert_eq!(img.version, "1.0.42");
        assert_eq!(img.board, Some("JADE_V1.1"));
        assert!(!img.compressed);
        let img = parse(&app(9, "JADE_V2C")).unwrap().unwrap();
        assert_eq!((img.chip, img.board), (Chip::Esp32S3, Some("JADE_V2C")));
        // Not Jade's: no board string.
        assert!(parse(&app(0, "OTHER")).unwrap().is_none());
        assert!(parse(b"\x7fELF").unwrap().is_none());
    }

    #[test]
    fn recognises_the_compressed_file() {
        let raw = app(9, "JADE_V2");
        let z = compcol::vec::compress_to_vec::<compcol::zlib::Zlib>(&raw).unwrap();
        let img = parse(&z).unwrap().unwrap();
        assert!(img.compressed);
        assert_eq!(img.app, raw);
        assert_eq!(img.board, Some("JADE_V2"));
    }

    #[test]
    fn lays_out_the_flash() {
        let img = parse(&app(0, "JADE")).unwrap().unwrap();
        let f = flash(&img, 4 << 20).unwrap();
        assert_eq!(&f[0x10000..0x10000 + img.app.len()], img.app.as_slice());
        const TABLE_OFFSET: usize = 0x9000;
        assert_eq!(&f[TABLE_OFFSET..TABLE_OFFSET + 2], &[0xAA, 0x50]);
        // Five entries, then the MD5 entry.
        assert_eq!(
            &f[TABLE_OFFSET + 5 * 32..TABLE_OFFSET + 5 * 32 + 2],
            &[0xEB, 0xEB]
        );
        assert_eq!(f[0x1000], 0xFF);
        assert_eq!(app_offset(Chip::Esp32S3), 0x20000);
    }
}
