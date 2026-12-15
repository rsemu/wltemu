//! Foundation Passport firmware images (`v<version>-founders-passport.bin`,
//! `v<version>-passport.bin`).
//!
//! Established black-box from the published images (v2.3.5, v2.4.0;
//! 2026-12-06; the Batch 2 images v2.0.1 and v2.3.8 to v2.4.0, 2026-12-15).
//! The firmware's source is not read (CLAUDE.md: it derives from Coldcard's
//! and is partly GPL).
//!
//! ```text
//!   0x000  4   magic: "SSAP" ("PASS" read as a little-endian u32) on a
//!              Founder's Edition image, "PASS" on a Passport ("Batch 2") one
//!   0x004  4   build time, Unix seconds, little-endian
//!   0x008  14  build date, ASCII, NUL-padded ("Feb 09, 2026")
//!   0x016  8   version, ASCII, NUL-padded ("2.4.0")
//!   0x01E  4   length of the code that follows the header, little-endian
//!   0x022  ... signatures and key indices (not interpreted here)
//!   0x800      the code: a Cortex-M vector table, linked at 0x08020800
//! ```
//!
//! The length field equals the file length less the 2 KiB header in every
//! image looked at. The link address: of the words in the code that point
//! into it, 3177 land on the start of a NUL-preceded string with the vector
//! table at `0x08020800`, against at most 463 for any other base tried (so
//! the header itself sits at `0x08020000`, sector 1 of bank 1, with the
//! bootloader's 128 KiB sector 0 below it). A Batch 2 image is linked
//! 128 KiB higher: v2.4.0's code has 11 938 such words with the vector
//! table at `0x08040800`, against at most 5 357 for any other base from
//! `0x08000000` to `0x08060000` in 2 KiB steps, and its reset vector
//! (`0x08083EED`) lands on a function's start only there; so its header
//! sits at `0x08040000`, above a bootloader of 256 KiB (sectors 0 and 1).
//! Each edition's secrets page is the last 256 bytes below its header
//! (from the image's code: v2.4.0 Batch 2 reads `0x0803FF00`, `+0x20`,
//! `+0x29`, `+0x71` where the Founder's reads `0x0801FF00` and the same
//! offsets).

use alloc::string::String;

use super::le32;
use crate::{Error, Result};

/// The header magic of a Founder's Edition image.
pub const MAGIC: &[u8; 4] = b"SSAP";
/// The header magic of a Passport ("Batch 2") image: every `-passport.bin`
/// published, v2.0.1 to v2.4.0, has it, and every `-founders-passport.bin`
/// [`MAGIC`].
pub const MAGIC_BATCH2: &[u8; 4] = b"PASS";

/// Which board an image is built for, by its magic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    /// The Founder's Edition (2021): the Sharp memory LCD.
    Founders,
    /// The Passport of 2022 on ("Batch 2"): the colour IPS LCD.
    Batch2,
}

impl Edition {
    /// Where the header is programmed; the vector table follows it at
    /// `+HEADER_LEN`.
    #[must_use]
    pub fn base(self) -> u32 {
        match self {
            Edition::Founders => 0x0802_0000,
            Edition::Batch2 => 0x0804_0000,
        }
    }

    /// The bootloader's secrets page: the 256 bytes below [`Self::base`].
    #[must_use]
    pub fn secrets_page(self) -> u32 {
        self.base() - 0x100
    }

    /// The catalog's `internal` name for the board.
    #[must_use]
    pub fn internal(self) -> &'static str {
        match self {
            Edition::Founders => "founders",
            Edition::Batch2 => "batch2",
        }
    }
}
/// The header's length: the code starts here.
pub const HEADER_LEN: usize = 0x800;

/// A parsed image header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassportImage {
    /// The board it is built for.
    pub edition: Edition,
    /// Build time, Unix seconds.
    pub timestamp: u32,
    /// Build date as printed (`Feb 09, 2026`).
    pub date: String,
    /// Version (`2.4.0`).
    pub version: String,
    /// Length of the code after the header.
    pub code_len: u32,
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// Parse `bytes` as a Passport image. `Ok(None)` when the magic is not
/// there.
pub fn parse(bytes: &[u8]) -> Result<Option<PassportImage>> {
    let edition = if bytes.starts_with(MAGIC) {
        Edition::Founders
    } else if bytes.starts_with(MAGIC_BATCH2) {
        Edition::Batch2
    } else {
        return Ok(None);
    };
    if bytes.len() <= HEADER_LEN {
        return Err(Error::BadImage("Passport image shorter than its header"));
    }
    let code_len = le32(bytes, 0x1e).ok_or(Error::BadImage("Passport header"))?;
    if code_len as usize != bytes.len() - HEADER_LEN {
        return Err(Error::BadImage(
            "Passport image length does not match its header",
        ));
    }
    Ok(Some(PassportImage {
        edition,
        timestamp: le32(bytes, 4).ok_or(Error::BadImage("Passport header"))?,
        date: text(&bytes[0x08..0x16]),
        version: text(&bytes[0x16..0x1e]),
        code_len,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header() {
        let mut b = alloc::vec![0u8; HEADER_LEN + 8];
        b[..4].copy_from_slice(MAGIC);
        b[4..8].copy_from_slice(&0x698a_480eu32.to_le_bytes());
        b[8..20].copy_from_slice(b"Feb 09, 2026");
        b[0x16..0x1b].copy_from_slice(b"2.4.0");
        b[0x1e..0x22].copy_from_slice(&8u32.to_le_bytes());
        let p = parse(&b).unwrap().unwrap();
        assert_eq!(p.version, "2.4.0");
        assert_eq!(p.date, "Feb 09, 2026");
        assert_eq!(p.code_len, 8);
        assert_eq!(p.edition, Edition::Founders);
        b[..4].copy_from_slice(MAGIC_BATCH2);
        assert_eq!(parse(&b).unwrap().unwrap().edition, Edition::Batch2);
        b.push(0);
        assert!(parse(&b).is_err());
        assert!(parse(b"PK\x03\x04").unwrap().is_none());
    }
}
