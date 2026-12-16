//! A blank microSD card for the web panel: what a BitBox02 writes its
//! backup on, made the same way in the browser build and over the server.
//!
//! The firmware mounts the card with FatFs and never formats it (its
//! `sd_format` is built for its unit tests only: BitBox02 firmware
//! `src/sd.c`, Apache-2.0), so the card has to come formatted, as one from
//! a shop does. [`crate::fat::format`] makes such a card, but behind the
//! `fat` feature, which the browser build cannot link (Cargo.toml,
//! `fstool`); a session the page records has to replay bit for bit on the
//! server, so both make this one, `no_std` and with nothing to choose.
//!
//! The layout follows Microsoft's FAT specification (*FAT32 File System
//! Specification*, version 1.03: the BPB, "FAT Type Determination", the
//! FAT16 reserved entries) and the SD Association's for where the volume
//! starts (*Physical Layer Simplified Specification*, Part 2 File System:
//! an MBR, the partition 1 MiB in): a 32 MiB card, one FAT16 partition of
//! 2 KiB clusters, two FATs, 512 root entries. Every value a formatter
//! would take from the clock (the volume serial number) is fixed.

use alloc::vec;
use alloc::vec::Vec;

/// The card's size: what `card insert blank` gives a scenario
/// ([`crate::fat::DEFAULT_CARD`]).
pub const CARD_BYTES: usize = 32 << 20;
const SECTOR: usize = 512;
/// The partition's first sector (1 MiB in).
const START: usize = 2048;
const RESERVED: usize = 1;
const FATS: usize = 2;
const ROOT_ENTRIES: usize = 512;
const PER_CLUSTER: usize = 4;
/// "WEMU", as [`crate::fat`]'s cards.
const SERIAL: u32 = 0x5745_4d55;

/// A freshly formatted card's image.
pub fn blank() -> Vec<u8> {
    let mut img = vec![0u8; CARD_BYTES];
    let total = CARD_BYTES / SECTOR - START;
    let root = ROOT_ENTRIES * 32 / SECTOR;
    // The FAT's size: enough two-byte entries for every cluster the rest
    // leaves room for, plus the two reserved ones.
    let mut fat = 1;
    loop {
        let clusters = (total - RESERVED - root - FATS * fat) / PER_CLUSTER;
        let need = ((clusters + 2) * 2).div_ceil(SECTOR);
        if need <= fat {
            debug_assert!(
                (4085..65525).contains(&clusters),
                "FAT16 by its cluster count"
            );
            break;
        }
        fat = need;
    }
    // The MBR: one partition, FAT16 with LBA addressing (0x0E).
    let p = 0x1be;
    img[p + 4] = 0x0e;
    img[p + 8..p + 12].copy_from_slice(&(START as u32).to_le_bytes());
    img[p + 12..p + 16].copy_from_slice(&(total as u32).to_le_bytes());
    // CHS fields unused (LBA): the conventional "past 8 GiB" values.
    img[p + 1..p + 4].copy_from_slice(&[0xfe, 0xff, 0xff]);
    img[p + 5..p + 8].copy_from_slice(&[0xfe, 0xff, 0xff]);
    img[0x1fe] = 0x55;
    img[0x1ff] = 0xaa;
    // The boot sector and its BPB.
    let b = &mut img[START * SECTOR..(START + 1) * SECTOR];
    b[..3].copy_from_slice(&[0xeb, 0x3c, 0x90]);
    b[3..11].copy_from_slice(b"WLTEMU  ");
    b[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes());
    b[13] = PER_CLUSTER as u8;
    b[14..16].copy_from_slice(&(RESERVED as u16).to_le_bytes());
    b[16] = FATS as u8;
    b[17..19].copy_from_slice(&(ROOT_ENTRIES as u16).to_le_bytes());
    if total < 0x10000 {
        b[19..21].copy_from_slice(&(total as u16).to_le_bytes());
    } else {
        b[32..36].copy_from_slice(&(total as u32).to_le_bytes());
    }
    b[21] = 0xf8;
    b[22..24].copy_from_slice(&(fat as u16).to_le_bytes());
    b[24..26].copy_from_slice(&63u16.to_le_bytes());
    b[26..28].copy_from_slice(&255u16.to_le_bytes());
    b[28..32].copy_from_slice(&(START as u32).to_le_bytes());
    b[36] = 0x80;
    b[38] = 0x29;
    b[39..43].copy_from_slice(&SERIAL.to_le_bytes());
    b[43..54].copy_from_slice(b"NO NAME    ");
    b[54..62].copy_from_slice(b"FAT16   ");
    b[510] = 0x55;
    b[511] = 0xaa;
    // Each FAT: the media byte in entry 0, end of chain in entry 1.
    for n in 0..FATS {
        let at = (START + RESERVED + n * fat) * SECTOR;
        img[at..at + 4].copy_from_slice(&[0xf8, 0xff, 0xff, 0xff]);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fat16_volume_in_one_partition() {
        let img = blank();
        assert_eq!(img.len(), CARD_BYTES);
        assert_eq!(&img[0x1fe..0x200], &[0x55, 0xaa]);
        let b = &img[START * SECTOR..];
        assert_eq!(&b[54..62], b"FAT16   ");
        let fat = usize::from(u16::from_le_bytes([b[22], b[23]]));
        let total = usize::from(u16::from_le_bytes([b[19], b[20]]));
        let clusters = (total - RESERVED - 32 - FATS * fat) / PER_CLUSTER;
        assert!((4085..65525).contains(&clusters), "{clusters}");
        assert!((clusters + 2) * 2 <= fat * SECTOR);
        assert_eq!(blank(), img, "the same bytes every time");
    }

    #[cfg(feature = "fat")]
    #[test]
    fn the_fat_module_mounts_it() {
        let mut img = blank();
        crate::fat::write(&mut img, "hello.txt", b"hi").unwrap();
        assert_eq!(crate::fat::read(&img, "hello.txt").unwrap(), b"hi");
    }
}
