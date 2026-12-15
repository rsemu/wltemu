//! The Coldcard Mk2 board: the Mk3's wiring on rsemu's STM32L476 (for the
//! Mk2's L475) with an ATECC508A, and the firewall the L476 file leaves out
//! (rsemu#275) spliced in.
//!
//! Vendor firmware is never committed (CLAUDE.md), so these tests boot
//! synthetic images. What the archive's releases do on it is
//! `scenarios/coldcard-mk2-boot.wlt` (docs/wallets/coldcard.md, "Mk2").

#![cfg(feature = "coldcard")]

use wltemu::wallet::open;

/// A DfuSe file with these elements in one target (ST UM0391, as the
/// parser's own tests build it).
fn dfuse(elements: &[(u32, &[u8])]) -> Vec<u8> {
    let mut el = Vec::new();
    for (address, data) in elements {
        el.extend_from_slice(&address.to_le_bytes());
        el.extend_from_slice(&(data.len() as u32).to_le_bytes());
        el.extend_from_slice(data);
    }
    let mut t = b"Target".to_vec();
    t.push(0);
    t.extend_from_slice(&0u32.to_le_bytes());
    t.extend_from_slice(&[0u8; 255]);
    t.extend_from_slice(&(el.len() as u32).to_le_bytes());
    t.extend_from_slice(&(elements.len() as u32).to_le_bytes());
    t.extend_from_slice(&el);
    let mut f = b"DfuSe\x01".to_vec();
    f.extend_from_slice(&((11 + t.len()) as u32).to_le_bytes());
    f.push(1);
    f.extend_from_slice(&t);
    f.extend_from_slice(&[0, 0, 0x11, 0xdf, 0x83, 0x04, 0x1a, 0x01]);
    f.extend_from_slice(b"UFD\x10");
    let mut crc = 0xFFFF_FFFFu32;
    for &b in &f {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    f.extend_from_slice(&crc.to_le_bytes());
    f
}

/// Boot code whose reset handler is a `b .` at `0x0800_0000 + at`.
fn spin_at(at: usize) -> Vec<u8> {
    let mut bl = vec![0xFFu8; at + 4];
    // SP at the top of the L476's 96 KiB SRAM1.
    bl[0..4].copy_from_slice(&0x2001_8000u32.to_le_bytes());
    bl[4..8].copy_from_slice(&(0x0800_0001 + at as u32).to_le_bytes());
    bl[at..at + 2].copy_from_slice(&[0xfe, 0xe7]);
    bl
}

#[test]
fn the_board_builds_and_runs_a_synthetic_image() {
    let img = dfuse(&[(0x0800_8000, &[0u8; 16]), (0x0800_0000, &spin_at(0x100))]);
    let mut w = open("coldcard-mk2", &img).expect("board builds");
    w.run_for(5_000_000).expect("runs");
    let f = w.frame();
    assert_eq!((f.width, f.height), (128, 64));
    assert!(w.diag().contains("pc=0x08000100"), "{}", w.diag());
    // Its TRNGs are the MCU's and the 508A's.
    let m = w.model();
    let names: Vec<_> = m.entropy_sources().map(|c| c.part).collect();
    assert_eq!(names, ["STM32L475RG", "ATECC508A"]);
    assert_eq!(w.entropy().len(), 2);
}

/// The firewall is in the bus: its registers answer (an L476 without it
/// bus-faults at `FIREWALL_BASE`, rsemu#275). A program that writes
/// `FW_CSSA` and spins is still spinning, with no bus fault.
#[test]
fn the_firewall_answers() {
    let mut bl = spin_at(0x100);
    // 0x100: ldr r0, [pc, #8] ; movs r1, #0 ; str r1, [r0] ; b .
    // (the literal FIREWALL_BASE at 0x10c).
    bl.resize(0x110, 0xFF);
    bl[0x100..0x108].copy_from_slice(&[0x02, 0x48, 0x00, 0x21, 0x01, 0x60, 0xfe, 0xe7]);
    bl[0x10c..0x110].copy_from_slice(&0x4001_1c00u32.to_le_bytes());
    let img = dfuse(&[(0x0800_8000, &[0u8; 16]), (0x0800_0000, &bl)]);
    let mut w = open("coldcard-mk2", &img).unwrap();
    w.run_for(5_000_000).unwrap();
    let d = w.diag();
    assert!(d.contains("pc=0x08000106"), "{d}");
    assert!(d.contains("bus-faults=0"), "{d}");
}

/// A Mk2 runs its own bootloader: one given beside a release replaces the
/// release's (the archive's carry the Mk3's, which stops on the 508A). On
/// the Mk3 the release's own bootloader stays, as before.
#[test]
fn a_supplied_bootloader_replaces_the_releases_on_a_mk2() {
    let release = dfuse(&[(0x0800_8000, &[0u8; 16]), (0x0800_0000, &spin_at(0x100))]);
    let own = dfuse(&[(0x0800_0000, &spin_at(0x200))]);
    let mut w = wltemu::wallet::open_with("coldcard-mk2", &release, Some(&own)).unwrap();
    w.run_for(5_000_000).unwrap();
    assert!(w.diag().contains("pc=0x08000200"), "{}", w.diag());
    let mut w = wltemu::wallet::open_with("coldcard-mk3", &release, Some(&own)).unwrap();
    w.run_for(5_000_000).unwrap();
    assert!(w.diag().contains("pc=0x08000100"), "{}", w.diag());
    // Without one, the release's runs.
    let mut w = open("coldcard-mk2", &release).unwrap();
    w.run_for(5_000_000).unwrap();
    assert!(w.diag().contains("pc=0x08000100"), "{}", w.diag());
}
