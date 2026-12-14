//! The Safe 7's Bluetooth co-processor: an nRF52832 [?] running the "Trezor
//! BLE Gateway" application the firmware carries, on the U5's own board
//! (rsemu's `nrf52832-chip` template, `instance ble` in
//! `machines/trezor-t3w1.board`), behind a **stand-in for its bootloader**
//! (CLAUDE.md, *Accuracy is the product*).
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
//! The bootloader (MCUboot with serial recovery, by the protocol the
//! firmware speaks to it on USART3: MCUmgr SMP over the serial console) is
//! not published.
//!
//! # What is modelled
//!
//! The application is **the real one**, on rsemu's nRF52832 (its UARTE0 on
//! the USART3 link, its SPIM0 clocking the U5's SPI1 as a slave, its pins
//! wired to the U5's GPIOs: the board file). Its flash ([`flash`]) holds the
//! image in slot 0 and, where MCUboot would be, **a stand-in for the
//! bootloader** ([`HANDOVER`]): at reset it samples P0.14, the strap the
//! U5 drives from PE15 [?]; low, it hands over to slot 0 as MCUboot does
//! (VTOR, stack, reset vector); high, it waits, a bootloader in serial
//! recovery that answers nothing. Not modelled: MCUboot's checks of the
//! image, its serial recovery (the SMP the firmware sends when it straps
//! the part: in the runs so far it does not once the application answers),
//! the radio's air (rsemu's packet-level RADIO is there with no peer; the
//! application never starts it in the runs so far).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::{Error, Result};

/// The nRF52832's flash: 512 KiB (PS v1.4 §9).
pub const FLASH_SIZE: usize = 512 << 10;
/// Slot 0, where the application is linked (from the image: its link base).
pub const SLOT0: usize = 0xe000;
/// Where the hand-over stand-in's code starts, past its vector table.
const HANDOVER_AT: usize = 0x40;
/// Its initial stack pointer: the top of the 64 KiB of RAM.
const HANDOVER_SP: u32 = 0x2001_0000;

/// The stand-in for MCUboot's hand-over, Thumb code at [`HANDOVER_AT`]
/// (assembled from this, ours):
///
/// ```text
///   ldr  r0, =0x50000738   @ PIN_CNF[14] (PS v1.4 §21.3)
///   movs r1, #4            @ input connected, pull-down
///   str  r1, [r0]
///   ldr  r2, =0x50000510   @ IN
///   ldr  r3, [r2]
///   movs r1, #2            @ PIN_CNF[14] back to its reset value
///   str  r1, [r0]
///   lsls r3, r3, #17       @ P0.14 into N
///   bmi  hold              @ strapped: stay in the "bootloader"
///   ldr  r0, app           @ slot 0's vector table
///   ldr  r1, =0xE000ED08   @ VTOR
///   str  r0, [r1]
///   ldr  r1, [r0]
///   msr  msp, r1
///   ldr  r1, [r0, #4]
///   bx   r1
/// hold:
///   wfi
///   b    hold
///   nop
/// app: .word <slot 0 + header>      @ at +0x28, patched by `flash`
///   .word 0x50000738, 0x50000510, 0xE000ED08
/// ```
pub const HANDOVER: [u8; 0x38] = [
    0x0a, 0x48, 0x04, 0x21, 0x01, 0x60, 0x0a, 0x4a, 0x13, 0x68, 0x02, 0x21, 0x01, 0x60, 0x5b, 0x04,
    0x07, 0xd4, 0x05, 0x48, 0x07, 0x49, 0x08, 0x60, 0x01, 0x68, 0x81, 0xf3, 0x08, 0x88, 0x41, 0x68,
    0x08, 0x47, 0x30, 0xbf, 0xfd, 0xe7, 0x00, 0xbf, 0x00, 0xe2, 0x00, 0x00, 0x38, 0x07, 0x00, 0x50,
    0x10, 0x05, 0x00, 0x50, 0x08, 0xed, 0x00, 0xe0,
];
/// Where in [`HANDOVER`] the address of slot 0's vector table goes.
const HANDOVER_APP: usize = 0x28;
/// Where in [`HANDOVER`] its `hold` loop is (every other vector's target).
const HANDOVER_HOLD: usize = 0x22;

/// The application's settings partition (Zephyr's `storage_partition`):
/// `0x7A000`, 24 KiB, six 4 KiB sectors (nRF52832 PS v1.4 §11: the NVMC's
/// page). From the image: its flash-area table (`0x3685C`, entries of id,
/// device, offset and size) lists the MCUboot partition at 0 (48 KiB),
/// 8 KiB at `0xC000`, slot 0 at `0xE000` (432 KiB) and id 6 here; running
/// it, the application keeps its settings (`bt/name`, `bt/hash`) in the
/// first sector.
pub const STORAGE: usize = 0x7a000;
/// One sector of it.
const SECTOR: usize = 0x1000;
/// Zephyr NVS's allocation table entry: 8 bytes.
const ATE: usize = 8;
/// Zephyr's settings-on-NVS ids: the highest name id in use, the first
/// name id, and the offset from a name's id to its value's.
const NAMECNT_ID: u16 = 0x8000;
const NAME_ID: u16 = 0x8001;
const VALUE_OFFSET: u16 = 0x4000;

/// CRC-8 as Zephyr NVS seals its ATEs: polynomial 0x07, initial 0xFF.
fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0xffu8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// The first sector of the settings partition holding `entries` (name,
/// value) and nothing else: Zephyr's settings on NVS, as a factory
/// writing them with the application's own `settings_save_one` leaves it.
///
/// The layout is what the application itself writes, read back here after
/// it stored `bt/name` and `bt/hash` on an erased partition (black-box;
/// Zephyr's NVS is Apache-2.0 and documents the same): data from the
/// sector's start up, each item padded to the 4-byte write block with
/// `0xFF`; 8-byte ATEs (`id`, `offset`, `len`, all u16 LE, `part` = 0xFF,
/// then a CRC-8 of the seven) from its end down, the last slot left
/// erased (the sector is open), the one before it the "GC done" ATE (id
/// `0xFFFF`, empty). Each new setting is three writes: the name count
/// (`0x8000`, the highest name id), the value (its name id + `0x4000`),
/// the name (from `0x8001` up).
pub fn nvs_sector(entries: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut sector = vec![0xffu8; SECTOR];
    let mut data = 0usize;
    let mut ate = SECTOR - 2 * ATE;
    let put = |sector: &mut Vec<u8>, id: u16, bytes: &[u8], at: &mut usize, ate: &mut usize| {
        let len = bytes.len();
        if *at + len.next_multiple_of(4) + ATE > *ate {
            return Err(Error::BadImage(
                "the BLE part's settings do not fit a sector",
            ));
        }
        sector[*at..*at + len].copy_from_slice(bytes);
        let mut e = [0xffu8; ATE];
        e[..2].copy_from_slice(&id.to_le_bytes());
        e[2..4].copy_from_slice(&(*at as u16).to_le_bytes());
        e[4..6].copy_from_slice(&(len as u16).to_le_bytes());
        e[7] = crc8(&e[..7]);
        sector[*ate..*ate + ATE].copy_from_slice(&e);
        *at += len.next_multiple_of(4);
        *ate -= ATE;
        Ok(())
    };
    // The GC-done marker: id 0xFFFF, offset 0, length 0.
    let mut gc = [0u8; ATE];
    gc[..2].copy_from_slice(&0xffffu16.to_le_bytes());
    gc[6] = 0xff;
    gc[7] = crc8(&gc[..7]);
    sector[ate..ate + ATE].copy_from_slice(&gc);
    ate -= ATE;
    for (n, (name, value)) in entries.iter().enumerate() {
        let id = NAME_ID + n as u16;
        put(
            &mut sector,
            NAMECNT_ID,
            &id.to_le_bytes(),
            &mut data,
            &mut ate,
        )?;
        put(&mut sector, id + VALUE_OFFSET, value, &mut data, &mut ate)?;
        put(&mut sector, id, name.as_bytes(), &mut data, &mut ate)?;
    }
    Ok(sector)
}

/// The nRF52's flash: `image` (the MCUboot image a firmware carries, from
/// its header on) in slot 0, the hand-over stand-in at 0, and `settings`
/// (name, value) in the settings partition ([`nvs_sector`]), as a factory
/// leaves them.
pub fn flash(image: &[u8], settings: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    if image.len() < 0x20 || SLOT0 + image.len() > FLASH_SIZE {
        return Err(Error::BadImage(
            "the BLE image does not fit the nRF52's slot 0",
        ));
    }
    let hdr = usize::from(u16::from_le_bytes([image[8], image[9]]));
    let mut flash = vec![0xffu8; FLASH_SIZE];
    flash[SLOT0..SLOT0 + image.len()].copy_from_slice(image);
    // The vector table: the stack, the reset vector at the code, every
    // other exception to the hold loop.
    let at = |off: usize| (off as u32) | 1;
    flash[..4].copy_from_slice(&HANDOVER_SP.to_le_bytes());
    for v in 1..HANDOVER_AT / 4 {
        let target = if v == 1 {
            at(HANDOVER_AT)
        } else {
            at(HANDOVER_AT + HANDOVER_HOLD)
        };
        flash[v * 4..v * 4 + 4].copy_from_slice(&target.to_le_bytes());
    }
    let mut code = HANDOVER;
    code[HANDOVER_APP..HANDOVER_APP + 4].copy_from_slice(&((SLOT0 + hdr) as u32).to_le_bytes());
    flash[HANDOVER_AT..HANDOVER_AT + code.len()].copy_from_slice(&code);
    if !settings.is_empty() {
        flash[STORAGE..STORAGE + SECTOR].copy_from_slice(&nvs_sector(settings)?);
    }
    Ok(flash)
}

/// STOP-GAP (rsemu#265): the page of the Cortex-M4's ROM table at
/// `0xF0000000` (Armv7-M ARM, ROM table; nRF52832 PS v1.4 §9), which
/// rsemu's `nrf52832-chip` template does not map: its peripheral ID word
/// PID0 (`0xFE0`) = 0x06 tells Nordic's MDK it runs on an nRF52832 (its
/// errata checks read it, from the image's code); the other words read 0.
pub fn romtable() -> Vec<u8> {
    let mut page = vec![0u8; 4096];
    page[0xfe0] = 0x06;
    page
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
    fn the_flash_hands_over_to_slot_0() {
        let mut img = vec![0u8; 0x400];
        img[8..10].copy_from_slice(&0x200u16.to_le_bytes());
        let f = flash(&img, &[]).unwrap();
        assert_eq!(&f[..4], &HANDOVER_SP.to_le_bytes());
        assert_eq!(&f[4..8], &0x41u32.to_le_bytes());
        assert_eq!(&f[8..12], &0x63u32.to_le_bytes());
        assert_eq!(&f[0x68..0x6c], &0xe200u32.to_le_bytes());
        assert_eq!(f[SLOT0 + 8], 0x00);
        assert_eq!(f.len(), FLASH_SIZE);
    }

    /// The sector the application itself wrote on an erased partition
    /// (2.13.1's BLE Gateway 1.0.2, read back with a debugger read): the
    /// same bytes for the same settings.
    #[test]
    fn the_settings_sector_is_the_one_the_application_writes() {
        let hash = [
            0x0e, 0xdf, 0x59, 0x3f, 0xef, 0xbb, 0x30, 0xde, 0x4c, 0x3d, 0x09, 0x70, 0x37, 0x08,
            0x26, 0x5e,
        ];
        let s = nvs_sector(&[("bt/name", b"Trezor BLE"), ("bt/hash", &hash)]).unwrap();
        assert_eq!(&s[..4], &[0x01, 0x80, 0xff, 0xff]);
        assert_eq!(&s[4..14], b"Trezor BLE");
        assert_eq!(&s[0x10..0x17], b"bt/name");
        assert_eq!(&s[0x18..0x1c], &[0x02, 0x80, 0xff, 0xff]);
        assert_eq!(&s[0x1c..0x2c], &hash);
        assert_eq!(&s[0x2c..0x33], b"bt/hash");
        assert!(s[0x34..0xfc0].iter().all(|&b| b == 0xff));
        let ates: [[u8; 8]; 7] = [
            [0x02, 0x80, 0x2c, 0x00, 0x07, 0x00, 0xff, 0x06],
            [0x02, 0xc0, 0x1c, 0x00, 0x10, 0x00, 0xff, 0x92],
            [0x00, 0x80, 0x18, 0x00, 0x02, 0x00, 0xff, 0xa6],
            [0x01, 0x80, 0x10, 0x00, 0x07, 0x00, 0xff, 0xa0],
            [0x01, 0xc0, 0x04, 0x00, 0x0a, 0x00, 0xff, 0xfa],
            [0x00, 0x80, 0x00, 0x00, 0x02, 0x00, 0xff, 0x8d],
            [0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0x5c],
        ];
        assert_eq!(s[0xfc0..0xff8], ates.concat()[..]);
        assert_eq!(&s[0xff8..], &[0xff; 8]);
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
