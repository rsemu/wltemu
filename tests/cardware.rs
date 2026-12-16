//! The Cardware board: it composes, realizes, runs from `0x08000000`, and
//! takes a camera picture.
//!
//! Firmware is never committed (CLAUDE.md), and Cardware publishes none:
//! the CI test boots a synthetic image, a vector table and a loop. An image
//! built with `tools/cardware/build.sh` can be pointed at with
//! `WLTEMU_CARDWARE_BIN`; it is then booted to its onboarding screen and
//! driven with the buttons.

#![cfg(feature = "cardware")]

use wltemu::wallet::{CameraImage, InputEvent, open};

/// A vector table at `0x08000000`: the stack at the top of the AXI SRAM,
/// every vector a `b .` at `0x08000040`.
fn image() -> Vec<u8> {
    let mut f = vec![0u8; 0x44];
    f[0..4].copy_from_slice(&0x2408_0000u32.to_le_bytes());
    for v in 1..16 {
        f[v * 4..v * 4 + 4].copy_from_slice(&0x0800_0041u32.to_le_bytes());
    }
    f[0x40..0x42].copy_from_slice(&[0xfe, 0xe7]);
    f
}

#[test]
fn the_board_runs_an_image_from_the_start_of_flash() {
    let mut w = open("cardware", &image()).expect("board builds");
    w.run_for(2_000_000).expect("runs");
    let d = w.diag();
    assert!(d.contains("pc=0x08000040"), "{d}");
    let f = w.frame();
    assert_eq!((f.width, f.height), (128, 160));
    // A picture in front of the lens is encoded for the sensor.
    let qr = CameraImage::qr(b"(0/1)test").expect("a QR code");
    w.camera(Some(qr)).expect("the camera takes it");
    w.camera(None).expect("and takes it away");
    w.input(InputEvent::Button {
        index: 1,
        down: true,
    });
    w.run_for(1_000_000).expect("runs with a button down");
}

/// The front ends' image report knows it (the web UI inspects an image
/// before it opens it).
#[test]
fn the_image_report_names_it() {
    let r = wltemu::json::image_report(&image());
    assert_eq!(r, "{\"format\":\"cardware-flash\",\"size\":68}");
}

#[test]
fn another_image_is_refused() {
    // A Specter image's stack, and nothing at all.
    let mut other = image();
    other[0..4].copy_from_slice(&0x2005_0000u32.to_le_bytes());
    assert!(open("cardware", &other).is_err());
    assert!(open("cardware", &[0u8; 16]).is_err());
}

#[test]
fn the_scenarios_parse() {
    let inc = |name: &str| -> Result<String, String> {
        match name {
            "restore.inc" => Ok(include_str!("../scenarios/cardware/restore.inc").to_string()),
            _ => Err(format!("no {name}")),
        }
    };
    for text in [
        include_str!("../scenarios/cardware/restore.inc"),
        include_str!("../scenarios/cardware/first-screen.wlt"),
        include_str!("../scenarios/cardware/restore.wlt"),
    ] {
        wltemu::drive::script::parse_with(text, &mut |name| inc(name)).expect("parses");
    }
}

/// A built image, when `WLTEMU_CARDWARE_BIN` names one: the onboarding
/// screen, and `down` moving its selection.
#[test]
fn a_built_image_boots_to_onboarding() {
    let Some(path) = std::env::var_os("WLTEMU_CARDWARE_BIN") else {
        return;
    };
    let bytes = std::fs::read(path).expect("WLTEMU_CARDWARE_BIN");
    let mut w = open("cardware", &bytes).expect("board builds");
    // 4.4 s of virtual time to the onboarding screen, then let it settle.
    w.run_for(5_000_000_000).expect("boots");
    let before = w.frame().rgba.to_vec();
    w.input(InputEvent::Button {
        index: 3,
        down: true,
    });
    w.run_for(15_000_000).expect("runs");
    w.input(InputEvent::Button {
        index: 3,
        down: false,
    });
    w.run_for(300_000_000).expect("runs");
    assert_ne!(w.frame().rgba, &before[..], "down moved the selection");
    assert!(!w.diag().contains("cfsr="), "{}", w.diag());
}
