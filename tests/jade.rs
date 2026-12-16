//! Blockstream Jade: the boards build around a synthetic app image, and a
//! published image (`WLTEMU_JADE_IMAGE`, a file from
//! jadefw.blockstream.com, compressed or not; `wltemu fw fetch jade-v1-1
//! 1.0.42`) boots. `WLTEMU_JADE_MODEL` names the model (default
//! `jade-v1-1`), `WLTEMU_JADE_MS` how long it runs (default 10 s of virtual
//! time), `WLTEMU_JADE_PNG` where its last screen goes, `WLTEMU_JADE_FRAMES`
//! a directory for every new screen, `WLTEMU_JADE_TRACE` a line of state
//! every 100 ms, and `WLTEMU_JADE_KEYS=<ms>:<label>,...` buttons to press.

#![cfg(feature = "jade")]

use wltemu::wallet::jade::open_board;
use wltemu::wallet::{InputEvent, Wallet};

/// An ESP-IDF app image whose one segment loads `code` into IRAM and
/// starts it there, with Jade's app description and board string.
fn app(chip: u16, board: &str, code: &[u8]) -> Vec<u8> {
    // The description, then the code, in one IRAM segment at 0x40080000
    // (ESP32) / 0x40378000 (S3).
    let load: u32 = if chip == 0 { 0x4008_0000 } else { 0x4037_8000 };
    let mut seg = Vec::new();
    seg.extend_from_slice(&0xABCD_5432u32.to_le_bytes());
    seg.extend_from_slice(&[0; 12]);
    let mut v = [0u8; 32];
    v[..6].copy_from_slice(b"0.0.99");
    seg.extend_from_slice(&v);
    seg.extend_from_slice(&[0; 256 - 48]);
    seg.push(0);
    seg.extend_from_slice(board.as_bytes());
    seg.push(0);
    while seg.len() % 4 != 0 {
        seg.push(0);
    }
    let entry = load + seg.len() as u32;
    seg.extend_from_slice(code);
    while seg.len() % 4 != 0 {
        seg.push(0);
    }
    let mut a = vec![0u8; 24];
    a[0] = 0xE9;
    a[1] = 1; // one segment
    a[4..8].copy_from_slice(&entry.to_le_bytes());
    a[12..14].copy_from_slice(&chip.to_le_bytes());
    a.extend_from_slice(&load.to_le_bytes());
    a.extend_from_slice(&(seg.len() as u32).to_le_bytes());
    a.extend_from_slice(&seg);
    // The checksum byte (0xEF xor every segment byte), padded to 16.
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

#[test]
fn the_boards_build() {
    // `j .`: a loop in place (Xtensa J, offset -4: 0x00 0xff 0xff with op0=6).
    let spin = [0x06, 0xff, 0xff];
    for (model, chip, board) in [
        ("jade-v1", 0, "JADE"),
        ("jade-v1-1", 0, "JADE_V1.1"),
        ("jade-plus", 9, "JADE_V2"),
        ("jade-core", 9, "JADE_V2C"),
    ] {
        let img = app(chip, board, &spin);
        let mut w = open_board(model, &img).unwrap_or_else(|e| panic!("{model}: {e}"));
        w.run_for(1_000_000).expect("runs");
        // The other chip's image is refused.
        let other = app(9 - chip, board, &spin);
        assert!(open_board(model, &other).is_err(), "{model}");
    }
    // Another board's build is refused.
    assert!(open_board("jade-v1-1", &app(0, "JADE", &spin)).is_err());
}

/// A published image, when `WLTEMU_JADE_IMAGE` names one.
#[test]
fn a_release_boots() {
    let Some(path) = std::env::var_os("WLTEMU_JADE_IMAGE") else {
        return;
    };
    let bytes = std::fs::read(path).expect("WLTEMU_JADE_IMAGE");
    let model = std::env::var("WLTEMU_JADE_MODEL").unwrap_or_else(|_| "jade-v1-1".into());
    let ms: u64 = std::env::var("WLTEMU_JADE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let mut w = open_board(&model, &bytes).expect("board builds");
    let labels: Vec<&str> = match w.model().input.first() {
        Some(wltemu::catalog::Input::Buttons(l)) => l.to_vec(),
        _ => Vec::new(),
    };
    let keys: Vec<(u64, u8)> = std::env::var("WLTEMU_JADE_KEYS")
        .ok()
        .map(|v| {
            v.split(',')
                .map(|k| {
                    let (at, key) = k.split_once(':').expect("<ms>:<label>");
                    let index = labels.iter().position(|l| *l == key);
                    (at.parse().expect("ms"), index.expect("a label") as u8)
                })
                .collect()
        })
        .unwrap_or_default();
    // `WLTEMU_JADE_SEND=<ms>:<hex>,...`: bytes to send on the host link then.
    let send: Vec<(u64, Vec<u8>)> = std::env::var("WLTEMU_JADE_SEND")
        .ok()
        .map(|v| {
            v.split(',')
                .map(|item| {
                    let (at, hex) = item.split_once(':').expect("<ms>:<hex>");
                    let bytes = (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
                        .collect();
                    (at.parse().expect("ms"), bytes)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut done = 0;
    let mut shown = u64::MAX;
    let mut serial = Vec::new();
    while done < ms {
        for (at, b) in &send {
            if *at == done {
                w.usb_send(b);
            }
        }
        for &(at, index) in &keys {
            if at == done {
                w.input(InputEvent::Button { index, down: true });
                w.run_for(100_000_000).expect("runs");
                w.input(InputEvent::Button { index, down: false });
            }
        }
        // `WLTEMU_JADE_STEP=<ns>`: run in slices that short, a line of
        // trace each (bring-up).
        let step: u64 = std::env::var("WLTEMU_JADE_STEP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(100_000_000);
        let stop: u64 = std::env::var("WLTEMU_JADE_STOP_NS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(u64::MAX);
        for i in 0..100_000_000 / step {
            if done * 1_000_000 + i * step >= stop {
                done = ms;
                break;
            }
            w.run_for(step).expect("runs");
            if step < 100_000_000 && std::env::var_os("WLTEMU_JADE_TRACE").is_some() {
                eprintln!("  +{step} ns {}", w.diag());
            }
        }
        done += 100;
        serial.extend_from_slice(&w.usb_take());
        if std::env::var_os("WLTEMU_JADE_TRACE").is_some() {
            eprintln!("{done:>6} ms gen={} {}", w.frame().generation, w.diag());
        }
        if let Some(dir) = std::env::var_os("WLTEMU_JADE_FRAMES") {
            let f = w.frame();
            if f.generation != shown {
                shown = f.generation;
                let png = wltemu::drive::png::encode(f.width.into(), f.height.into(), f.rgba);
                std::fs::write(std::path::Path::new(&dir).join(format!("{done}.png")), png)
                    .expect("write PNG");
            }
        }
    }
    // `WLTEMU_JADE_PEEK=0x3ffb4084+0x8,...`: words to dump at the end.
    if let Ok(list) = std::env::var("WLTEMU_JADE_PEEK") {
        for item in list.split(',') {
            let (base, len) = item.split_once('+').unwrap_or((item, "0x4"));
            let p = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
            for a in (p(base)..p(base) + p(len)).step_by(4) {
                eprintln!("{a:#x}: {:x?}", w.peek32(a));
            }
        }
    }
    eprintln!(
        "serial: {} bytes {:?}",
        serial.len(),
        String::from_utf8_lossy(&serial)
    );
    eprintln!("{}", w.diag());
    if let Some(out) = std::env::var_os("WLTEMU_JADE_PNG") {
        let f = w.frame();
        let png = wltemu::drive::png::encode(f.width.into(), f.height.into(), f.rgba);
        std::fs::write(out, png).expect("write PNG");
    }
}

/// Bring-up: run `WLTEMU_JADE_STEP_AT` ms, then single-step core 0
/// `WLTEMU_JADE_STEPS` instructions, printing each PC and SP.
#[test]
fn single_step() {
    let (Some(path), Some(at)) = (
        std::env::var_os("WLTEMU_JADE_IMAGE"),
        std::env::var("WLTEMU_JADE_STEP_AT").ok(),
    ) else {
        return;
    };
    let bytes = std::fs::read(path).expect("image");
    let model = std::env::var("WLTEMU_JADE_MODEL").unwrap_or_else(|_| "jade-v1-1".into());
    let mut w = open_board(&model, &bytes).expect("board builds");
    let at_ns: u64 = at.parse::<u64>().expect("ns");
    w.run_for(at_ns).expect("runs");
    let n: usize = std::env::var("WLTEMU_JADE_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let c = w.core(0).expect("core 0").clone();
    for _ in 0..n {
        println!(
            "{:08x} sp={:08x} ps={:08x} cause={} a2={:08x} ws={:x} wb={:x}",
            c.pc(),
            c.a(1),
            c.sr(230).unwrap_or(0),
            c.sr(232).unwrap_or(0),
            c.a(2),
            c.sr(73).unwrap_or(0),
            c.sr(72).unwrap_or(0)
        );
        // `WLTEMU_JADE_STRING_AT=<pc>`: at that PC, print the C string a2
        // points at (an abort's message).
        if let Ok(v) = std::env::var("WLTEMU_JADE_STRING_AT")
            && u32::from_str_radix(v.trim_start_matches("0x"), 16).ok() == Some(c.pc())
        {
            let mut text = Vec::new();
            let mut a = u64::from(c.a(2));
            'read: for _ in 0..64 {
                let w = w.peek32(a & !3).unwrap_or(0).to_le_bytes();
                for b in &w[(a & 3) as usize..] {
                    if *b == 0 {
                        break 'read;
                    }
                    text.push(*b);
                }
                a = (a & !3) + 4;
            }
            println!("string: {:?}", String::from_utf8_lossy(&text));
            break;
        }
        c.step();
    }
}

#[test]
fn the_scenarios_parse() {
    // An include is named from the top scenario's directory: the v1.1's
    // and the Plus's are shared by the v1.0 and the Core as
    // `../jade-v1-1/...` and `../jade-plus/...`.
    let inc = |name: &str| -> Result<String, String> {
        let name = name
            .strip_prefix("../jade-v1-1/")
            .map(|n| ("v1-1", n))
            .or_else(|| name.strip_prefix("../jade-plus/").map(|n| ("plus", n)))
            .unwrap_or(("v1-1", name));
        Ok(match name {
            ("v1-1", "first-screen.inc") => include_str!("../scenarios/jade-v1-1/first-screen.inc"),
            ("v1-1", "restore-abandon.inc") => {
                include_str!("../scenarios/jade-v1-1/restore-abandon.inc")
            }
            ("v1-1", "words-abandon.inc") => {
                include_str!("../scenarios/jade-v1-1/words-abandon.inc")
            }
            ("v1-1", "letters-abandon.inc") => {
                include_str!("../scenarios/jade-v1-1/letters-abandon.inc")
            }
            ("plus", "first-screen.inc") => include_str!("../scenarios/jade-plus/first-screen.inc"),
            ("plus", "new-wallet.inc") => include_str!("../scenarios/jade-plus/new-wallet.inc"),
            ("plus", "restore-abandon.inc") => {
                include_str!("../scenarios/jade-plus/restore-abandon.inc")
            }
            ("plus", "words-abandon.inc") => {
                include_str!("../scenarios/jade-plus/words-abandon.inc")
            }
            ("plus", "letters-abandon.inc") => {
                include_str!("../scenarios/jade-plus/letters-abandon.inc")
            }
            (_, n) => return Err(format!("no {n}")),
        }
        .into())
    };
    for text in [
        include_str!("../scenarios/jade-v1-1/boot.wlt"),
        include_str!("../scenarios/jade-v1-1/new-wallet.wlt"),
        include_str!("../scenarios/jade-v1-1/restore-usb.wlt"),
        include_str!("../scenarios/jade-v1-1/sign-psbt.wlt"),
        include_str!("../scenarios/jade-v1/boot.wlt"),
        include_str!("../scenarios/jade-v1/new-wallet.wlt"),
        include_str!("../scenarios/jade-v1/restore-usb.wlt"),
        include_str!("../scenarios/jade-v1/sign-psbt.wlt"),
        include_str!("../scenarios/jade-plus/boot.wlt"),
        include_str!("../scenarios/jade-plus/new-wallet.wlt"),
        include_str!("../scenarios/jade-plus/restore-usb.wlt"),
        include_str!("../scenarios/jade-plus/sign-psbt.wlt"),
        include_str!("../scenarios/jade-core/boot.wlt"),
        include_str!("../scenarios/jade-core/new-wallet.wlt"),
        include_str!("../scenarios/jade-core/restore-usb.wlt"),
        include_str!("../scenarios/jade-core/sign-psbt.wlt"),
    ] {
        wltemu::drive::script::parse_with(text, &mut |name| inc(name)).expect("parses");
    }
}
