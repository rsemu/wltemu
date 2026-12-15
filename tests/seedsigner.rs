//! SeedSigner on the Raspberry Pi Zero: the board realizes with a card in
//! its socket, and rsemu's boot hand-off starts the kernel `config.txt`
//! names, as the Pi's firmware would.
//!
//! Firmware is never committed (CLAUDE.md), so the CI test boots a
//! synthetic card: a FAT volume whose `config.txt` names a one-instruction
//! kernel. A published SeedSigner OS image (`seedsigner_os.<v>.pi0.img`
//! from github.com/SeedSigner/seedsigner) can be pointed at with
//! `WLTEMU_SEEDSIGNER_IMG`; `WLTEMU_SEEDSIGNER_MS` sets how long it runs
//! (default 60 s of virtual time), `WLTEMU_SEEDSIGNER_PNG` where its last
//! screen goes and `WLTEMU_SEEDSIGNER_FRAMES` a directory for every new
//! screen (bring-up aids).

#![cfg(all(feature = "seedsigner", feature = "fat"))]

use wltemu::wallet::Wallet;
use wltemu::wallet::seedsigner::open_board;

/// A card the boot hand-off takes: `config.txt` naming `kernel.img`, and a
/// kernel that is `b .` at the load address.
fn card() -> Vec<u8> {
    let mut img = wltemu::fat::format(4 << 20, "BOOT").expect("format");
    wltemu::fat::write(&mut img, "config.txt", b"kernel=kernel.img\n").expect("config");
    // ARM `b .` (Architecture Reference Manual A8.8.18: cond AL, imm24 -2).
    wltemu::fat::write(&mut img, "kernel.img", &0xeaff_fffeu32.to_le_bytes()).expect("kernel");
    img
}

#[test]
fn the_hand_off_starts_the_card_kernel() {
    let img = card();
    let mut w = open_board("seedsigner", &img).expect("board builds");
    w.run_for(10_000_000).expect("runs");
    let diag = w.diag();
    // The firmware's documented load address for a 32-bit kernel.
    assert!(diag.starts_with("pc=0x00008000"), "{diag}");
    // The panel is the HAT's 240 x 240.
    let f = w.frame();
    assert_eq!((f.width, f.height), (240, 240));
}

#[test]
fn a_card_without_its_kernel_is_refused() {
    let mut img = wltemu::fat::format(4 << 20, "BOOT").expect("format");
    wltemu::fat::write(&mut img, "config.txt", b"kernel=zImage\n").expect("config");
    assert!(open_board("seedsigner", &img).is_err());
    // Not a card at all: another model's format, or nothing known.
    assert!(open_board("seedsigner", &[0u8; 4096]).is_err());
}

#[test]
fn the_scenarios_parse() {
    let inc = |name: &str| -> Result<String, String> {
        Ok(match name {
            "boot.inc" => include_str!("../scenarios/seedsigner/boot.inc"),
            "scan-abandon.inc" => include_str!("../scenarios/seedsigner/scan-abandon.inc"),
            "load-abandon.inc" => include_str!("../scenarios/seedsigner/load-abandon.inc"),
            "export-xpub.inc" => include_str!("../scenarios/seedsigner/export-xpub.inc"),
            _ => return Err(format!("no {name}")),
        }
        .to_string())
    };
    for text in [
        include_str!("../scenarios/seedsigner/boot.inc"),
        include_str!("../scenarios/seedsigner/scan-abandon.inc"),
        include_str!("../scenarios/seedsigner/load-abandon.inc"),
        include_str!("../scenarios/seedsigner/export-xpub.inc"),
        include_str!("../scenarios/seedsigner/first-screen.wlt"),
        include_str!("../scenarios/seedsigner/restore.wlt"),
        include_str!("../scenarios/seedsigner/new-seed-dice.wlt"),
        include_str!("../scenarios/seedsigner/sign-psbt.wlt"),
        include_str!("../scenarios/seedsigner/passphrase.wlt"),
    ] {
        wltemu::drive::script::parse_with(text, &mut |name| inc(name)).expect("parses");
    }
}

/// A published image, when `WLTEMU_SEEDSIGNER_IMG` names one.
#[test]
fn a_release_boots() {
    let Some(path) = std::env::var_os("WLTEMU_SEEDSIGNER_IMG") else {
        return;
    };
    let bytes = std::fs::read(path).expect("WLTEMU_SEEDSIGNER_IMG");
    let ms: u64 = std::env::var("WLTEMU_SEEDSIGNER_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000);
    let start = std::time::Instant::now();
    let mut w = open_board("seedsigner", &bytes).expect("board builds");
    let mut shown = u64::MAX;
    let mut done = 0;
    while done < ms {
        w.run_for(100_000_000).expect("runs");
        done += 100;
        let f = w.frame();
        if f.generation != shown {
            shown = f.generation;
            eprintln!(
                "{done:>6} ms virtual, {:>6.1} s host: a new screen; {}",
                start.elapsed().as_secs_f64(),
                w.diag()
            );
            if let Some(dir) = std::env::var_os("WLTEMU_SEEDSIGNER_FRAMES") {
                let png = wltemu::drive::png::encode(f.width.into(), f.height.into(), f.rgba);
                std::fs::write(std::path::Path::new(&dir).join(format!("{done}.png")), png)
                    .expect("write PNG");
            }
        }
    }
    eprintln!(
        "{ms} ms virtual in {:.1} s host",
        start.elapsed().as_secs_f64()
    );
    if let Some(out) = std::env::var_os("WLTEMU_SEEDSIGNER_PNG") {
        let f = w.frame();
        let png = wltemu::drive::png::encode(f.width.into(), f.height.into(), f.rgba);
        std::fs::write(out, png).expect("write PNG");
    }
}
