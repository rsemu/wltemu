//! The LNbits hardware wallet (Bowser): the T-Display board builds around a
//! synthetic release, and a published release (`WLTEMU_LNBITS_IMAGE`, a
//! `Bowser-*-lilygo_tdisplay.zip` from GitHub; `wltemu fw fetch
//! lnbits-tdisplay 0.8.3`) boots. `WLTEMU_LNBITS_MS` is how long it runs
//! (default 10 s of virtual time), `WLTEMU_LNBITS_PNG` where its last screen
//! goes, `WLTEMU_LNBITS_KEYS=<ms>:<label>,...` buttons to press,
//! `WLTEMU_LNBITS_SEND=<ms>:<text>,...` lines to send on the serial link;
//! what the board printed there is printed.

#![cfg(feature = "lnbits")]

use wltemu::wallet::lnbits::open_board;
use wltemu::wallet::{InputEvent, Wallet};

/// An ESP-IDF app image whose one segment starts `code` in IRAM.
fn app(code: &[u8]) -> Vec<u8> {
    let load: u32 = 0x4008_0000;
    let mut seg = Vec::new();
    seg.extend_from_slice(&0xABCD_5432u32.to_le_bytes());
    seg.extend_from_slice(&[0; 252]);
    let entry = load + seg.len() as u32;
    seg.extend_from_slice(code);
    while seg.len() % 4 != 0 {
        seg.push(0);
    }
    let mut a = vec![0u8; 24];
    a[0] = 0xE9;
    a[1] = 1;
    a[4..8].copy_from_slice(&entry.to_le_bytes());
    a.extend_from_slice(&load.to_le_bytes());
    a.extend_from_slice(&(seg.len() as u32).to_le_bytes());
    a.extend_from_slice(&seg);
    let mut ck = 0xEFu8;
    for b in &seg {
        ck ^= b;
    }
    while a.len() % 16 != 15 {
        a.push(0);
    }
    a.push(ck);
    a
}

/// CRC-32 (IEEE), for the zip below.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// A stored-only zip (PKWARE APPNOTE 4.3.7, 4.3.12, 4.3.16).
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut dir = Vec::new();
    for (name, data) in files {
        let crc = crc32(data);
        let local = out.len() as u32;
        let head = |sig: &[u8], out: &mut Vec<u8>, central: bool| {
            out.extend_from_slice(sig);
            if central {
                out.extend_from_slice(&[20, 0]);
            }
            out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&[0, 0]);
        };
        head(b"PK\x03\x04", &mut out, false);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        head(b"PK\x01\x02", &mut dir, true);
        dir.extend_from_slice(&[0; 10]);
        dir.extend_from_slice(&local.to_le_bytes());
        dir.extend_from_slice(name.as_bytes());
    }
    let at = out.len() as u32;
    let n = files.len() as u16;
    out.extend_from_slice(&dir);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
    out.extend_from_slice(&at.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn release(target: &str, code: &[u8]) -> Vec<u8> {
    let manifest = format!(
        r#"{{"name":"Bowser Wallet — {target}","version":"0.0.99","builds":[{{"chipFamily":"ESP32",
        "parts":[{{"path":"wallet.ino.bin","offset":65536}}]}}]}}"#
    );
    zip(&[
        ("manifest.json", manifest.as_bytes()),
        ("wallet.ino.bin", &app(code)),
    ])
}

#[test]
fn the_board_builds() {
    // `j .`: a loop in place.
    let spin = [0x06, 0xff, 0xff];
    let mut w = open_board("lnbits-tdisplay", &release("lilygo_tdisplay", &spin))
        .unwrap_or_else(|e| panic!("{e}"));
    w.run_for(1_000_000).expect("runs");
    assert_eq!((w.frame().width, w.frame().height), (240, 135));
    // Another board's build is refused, as is a board rsemu cannot build.
    assert!(open_board("lnbits-tdisplay", &release("esp32_2432s028r", &spin)).is_err());
    assert!(open_board("lnbits-cyd", &release("esp32_2432s028r", &spin)).is_err());
}

/// A published release, when `WLTEMU_LNBITS_IMAGE` names one.
#[test]
fn a_release_boots() {
    let Some(path) = std::env::var_os("WLTEMU_LNBITS_IMAGE") else {
        return;
    };
    let bytes = std::fs::read(path).expect("WLTEMU_LNBITS_IMAGE");
    let ms: u64 = std::env::var("WLTEMU_LNBITS_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let mut w = open_board("lnbits-tdisplay", &bytes).expect("board builds");
    let labels = ["accept", "cancel"];
    let keys: Vec<(u64, u8)> = std::env::var("WLTEMU_LNBITS_KEYS")
        .ok()
        .map(|v| {
            v.split(',')
                .map(|k| {
                    let (at, key) = k.split_once(':').expect("<ms>:<label>");
                    let index = labels.iter().position(|l| *l == key).expect("a label");
                    (at.parse().expect("ms"), index as u8)
                })
                .collect()
        })
        .unwrap_or_default();
    let send: Vec<(u64, String)> = std::env::var("WLTEMU_LNBITS_SEND")
        .ok()
        .map(|v| {
            v.split(',')
                .map(|item| {
                    let (at, text) = item.split_once(':').expect("<ms>:<text>");
                    (at.parse().expect("ms"), format!("{text}\n"))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = Vec::new();
    for t in (0..ms).step_by(10) {
        for &(at, k) in &keys {
            if at == t {
                w.input(InputEvent::Button {
                    index: k,
                    down: true,
                });
            }
            if at + 100 == t {
                w.input(InputEvent::Button {
                    index: k,
                    down: false,
                });
            }
        }
        for (at, text) in &send {
            if *at == t {
                w.usb_send(text.as_bytes());
            }
        }
        w.run_for(10_000_000).expect("runs");
        out.extend_from_slice(&w.usb_take());
        if t % 1000 == 0 {
            eprintln!("{t} ms: {}", w.diag());
        }
    }
    eprintln!("serial:\n{}", String::from_utf8_lossy(&out));
    if let Some(p) = std::env::var_os("WLTEMU_LNBITS_PNG") {
        let f = w.frame();
        let png = wltemu::drive::png::encode(f.width.into(), f.height.into(), f.rgba);
        std::fs::write(p, png).expect("png");
    }
}
