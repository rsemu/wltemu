//! A BitBox02 host session for a front end: the web UI's BitBox panel, over
//! the local server and in the browser alike, as [`crate::drive::trezor::live`]
//! is the Trezor one.
//!
//! The panel plays the BitBoxApp: the same [`Session`] a scenario's
//! `bitbox` steps drive (device info, the Noise pairing, encrypted
//! `Request`s, transaction signing, U2F), started and fed by one
//! JSON-in, JSON-out [`call`] on the [`Driver`] running the interactive
//! wallet, so `wltemu serve` (`bitbox*` WebSocket calls) and the wasm build
//! (`wltemu_bitbox`) are two transports over the same code.
//!
//! Beside it rides [`Fingers`]: taps and holds on the device's two touch
//! sliders, queued and played out over virtual time (a tap is a finger down
//! 200 ms, then 800 ms before the next, the timing the scenarios use). It
//! types a password or a recovery word on the device's keyboard, as the
//! `bitbox type` / `pin` / `word` / `words` steps do, and makes the
//! two-finger confirm gesture a mouse cannot. A person can do all of it on
//! the device face instead; nothing here reaches past the wallet's input
//! seam. docs/automation.md, "The BitBox02 host panel", is the protocol.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Keyboard, Op, SCHEMA, SWITCH, Session};
use crate::drive::Driver;
pub use crate::drive::fingers::Fingers;
use crate::drive::proto::{Ty, Value};
use crate::drive::trezor::live::{fields_from_json, logged_json, schema_json};
use crate::json::{self, Value as Json};
use crate::wallet::InputEvent;

/// Where the gestures touch the 128 x 64 picture (src/wallet/bitbox.rs, "The
/// sliders": its upper half the slider above the glass, the lower half the
/// one below): the lower slider's thirds, where the keyboard's three groups
/// are; the upper slider's right end (confirm, the check mark), left end
/// (back, cancel) and middle (the keyboard switch).
const GROUPS: [(u16, u16); 3] = [(15, 58), (64, 58), (113, 58)];
const CONFIRM: (u16, u16) = (122, 4);
const SWITCH_AT: (u16, u16) = (64, 4);

/// The confirm gesture: a finger on the upper slider's right end, one on
/// the lower's 300 ms later, both held 3 s until the arrows meet, then
/// lifted (as the scenarios hold them to confirm a password).
pub fn hold_both(f: &mut Fingers) {
    let (ux, uy) = CONFIRM;
    let down = |x, y, down| InputEvent::Touch { x, y, down };
    f.push(down(ux, uy, true), 300_000_000);
    f.push(down(ux, 60, true), 3_000_000_000);
    f.push(down(ux, uy, false), 0);
    f.push(down(ux, 60, false), 1_000_000_000);
}

/// Taps from [`super::password_taps`] / [`super::word_taps`]: a group of
/// the lower slider, or [`SWITCH`].
pub fn keys(f: &mut Fingers, taps: &[u8]) {
    for &t in taps {
        f.tap(if t == SWITCH {
            SWITCH_AT
        } else {
            GROUPS[usize::from(t)]
        });
    }
}

/// `{"session":true,"paired":b,"code":s,"busy":b,"fingers":n,"card":b|null,
/// "next":n,"entries":[...]}`: the history from entry `from` on (entries as
/// the Trezor panel's, [`logged_json`]: `name` the op or the `Response`'s
/// field, `fields` its fields). `card`: whether a card is in the slot,
/// `null` on a board without one (the Nova).
pub fn history_json(d: &Driver, from: usize) -> String {
    let Some(s) = d.attachment::<Session>() else {
        return String::from("{\"session\":false}");
    };
    let fingers = d.attachment::<Fingers>().map_or(0, Fingers::pending);
    let w = d.wallet();
    let card = if w.card_slots() == 0 {
        "null"
    } else if w.card(0).is_some() {
        "true"
    } else {
        "false"
    };
    let mut o = format!("{{\"session\":true,\"paired\":{},\"code\":", s.is_paired());
    json::string(&mut o, s.pairing_code());
    o.push_str(&format!(
        ",\"busy\":{},\"fingers\":{fingers},\"card\":{card},\"next\":{},\"entries\":[",
        s.is_busy(),
        s.history.len()
    ));
    for (i, l) in s.history.iter().enumerate().skip(from) {
        if i > from {
            o.push(',');
        }
        logged_json(&mut o, i, l);
    }
    o.push_str("]}");
    o
}

fn session(d: &mut Driver) -> Result<&mut Session, String> {
    d.attachment_mut::<Session>()
        .ok_or_else(|| String::from("no bitbox session (start one first)"))
}

fn fingers(d: &mut Driver) -> Result<&mut Fingers, String> {
    d.attachment_mut::<Fingers>()
        .ok_or_else(|| String::from("no bitbox session (start one first)"))
}

fn str_arg<'a>(args: &'a Json, k: &str) -> Result<&'a str, String> {
    args.get(k)
        .str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{k}: missing"))
}

/// Queue `op` and answer the history index its entries start at.
fn queue(d: &mut Driver, op: Op) -> Result<String, String> {
    let s = session(d)?;
    let index = s.history.len();
    s.queue(op);
    Ok(format!("{{\"index\":{index}}}"))
}

/// The words of a `bitbox sign-tx` step ([`super::sign::Signer::from_words`])
/// from `signTx`'s arguments: `account` (a path), `xpub`, `inputs`
/// `[{path, amount}]`, `outputs` `[{address, amount}]`, `change`
/// `[{path, amount}]`.
pub fn sign_words(args: &Json) -> Result<Vec<String>, String> {
    let text = |v: &Json, what: &str| -> Result<String, String> {
        match v {
            Json::Str(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
            Json::Num(n) if *n >= 0.0 && (*n as u64) as f64 == *n => Ok((*n as u64).to_string()),
            _ => Err(format!("{what}: missing")),
        }
    };
    let mut w = alloc::vec![
        text(args.get("account"), "account")?,
        text(args.get("xpub"), "xpub")?
    ];
    for (key, word, fields) in [
        ("inputs", "in", &["path", "amount"][..]),
        ("outputs", "out", &["address", "amount"][..]),
        ("change", "change", &["path", "amount"][..]),
    ] {
        for (i, e) in args.get(key).arr().iter().enumerate() {
            w.push(word.to_string());
            for f in fields {
                w.push(text(e.get(f), &format!("{key}[{i}].{f}"))?);
            }
        }
    }
    Ok(w)
}

/// Answer one front-end call on the interactive wallet's driver (`None`
/// while no wallet runs). `call` is one of:
///
/// - `schema`: the `Request`/`Response` messages as JSON (the Trezor
///   panel's [`schema_json`] shape; `Request`'s fields are the requests).
/// - `start`: attach a [`Session`] and [`Fingers`] (kept if attached);
///   answers as `history`.
/// - `stop`: detach both; `{"session":false}`.
/// - `history {from?}`: [`history_json`].
/// - `info`, `reset`, `pair`, `u2fInit`: queue that op; `{"index": n}`.
/// - `request {name, fields?}`: one encrypted `Request`, its oneof field
///   `name` with `fields` as the Trezor panel takes them (a path string for
///   a `keypath`, an enum by name, a message as an object).
/// - `signTx {account, xpub, inputs, outputs, change?}` ([`sign_words`]).
/// - `u2fRegister {appId, challenge}`, `u2fAuth {appId, challenge}`.
/// - `type {text, keyboard?}`: type letters and digits on the password
///   keyboard, from its `lower` case (the ATECC units, the passphrase) or
///   `digits` (the OPTIGA units' device password); `word {word}`: one
///   BIP-39 word on the recovery keyboard; `words {mnemonic}`: a 12- or
///   18-word phrase, each word confirmed. All queued on [`Fingers`].
/// - `tap {x, y}`, `confirm` (the upper slider's right end), `hold` (both
///   sliders, the confirm gesture), `wait {ms}` (the next waits that long:
///   for a screen to come up), `clearTaps`.
/// - `card {insert: true|false}`: a blank formatted card in
///   ([`super::card::blank`]), or the card out.
pub fn call(d: Option<&mut Driver>, call: &str, args: &Json) -> Result<String, String> {
    if call == "schema" {
        return Ok(schema_json(&SCHEMA));
    }
    let Some(d) = d else {
        return match call {
            "history" | "stop" => Ok(String::from("{\"session\":false}")),
            _ => Err(String::from("no wallet is running")),
        };
    };
    if let Some(s) = d.attachment_mut::<Session>() {
        // Results are read from the history; nothing takes the inbox.
        s.inbox.clear();
        s.log.clear();
    }
    match call {
        "start" => {
            if d.attachment::<Session>().is_none() {
                let mut s = Session::new();
                s.auto_interface = true;
                d.attach(Box::new(s));
            }
            if d.attachment::<Fingers>().is_none() {
                d.attach(Box::new(Fingers::default()));
            }
            Ok(history_json(d, 0))
        }
        "stop" => {
            d.detach::<Session>();
            d.detach::<Fingers>();
            Ok(String::from("{\"session\":false}"))
        }
        "history" => {
            let from = args.get("from").num().unwrap_or(0.0).max(0.0) as usize;
            Ok(history_json(d, from))
        }
        "info" => queue(d, Op::Info),
        "reset" => queue(d, Op::Reset),
        "pair" => queue(d, Op::Pair),
        "u2fInit" => queue(d, Op::U2fInit),
        "u2fRegister" | "u2fAuth" => {
            let app = str_arg(args, "appId")?.to_string();
            let challenge = str_arg(args, "challenge")?.to_string();
            queue(
                d,
                if call == "u2fRegister" {
                    Op::U2fRegister(app, challenge)
                } else {
                    Op::U2fAuthenticate(app, challenge)
                },
            )
        }
        "request" => {
            let name = str_arg(args, "name")?;
            let req = SCHEMA.message("Request").expect("in the schema");
            let f = req
                .fields
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| format!("Request has no {name}"))?;
            let Ty::Msg(m) = f.ty else {
                unreachable!("every Request field is a message")
            };
            let def = SCHEMA.message(m).expect("in the schema");
            let inner = fields_from_json(&SCHEMA, def, args.get("fields"))?;
            queue(
                d,
                Op::Request(alloc::vec![(name.to_string(), Value::Msg(inner))]),
            )
        }
        "signTx" => {
            let signer = super::sign::Signer::from_words(&sign_words(args)?)?;
            queue(d, Op::SignTx(Box::new(signer)))
        }
        "type" | "word" | "words" => {
            let words: Vec<&str> = outscript::bip39::Language::English.words().collect();
            let taps: Vec<Vec<u8>> = match call {
                "type" => {
                    let start = match args.get("keyboard").str().unwrap_or("lower") {
                        "lower" => Keyboard::Lower,
                        "digits" => Keyboard::Digits,
                        k => return Err(format!("keyboard: lower or digits, not {k}")),
                    };
                    // The device password's keyboard has no special
                    // characters; letters and digits are typed alike.
                    alloc::vec![super::password_taps(str_arg(args, "text")?, start, false)?]
                }
                "word" => alloc::vec![super::word_taps(str_arg(args, "word")?.trim(), &words)?],
                _ => super::mnemonic_taps(str_arg(args, "mnemonic")?)?,
            };
            let n = taps.len();
            let f = fingers(d)?;
            for (i, t) in taps.iter().enumerate() {
                keys(f, t);
                if call == "words" {
                    // The word's check mark; the last word is shown again
                    // to confirm (as `bitbox words`).
                    f.tap(CONFIRM);
                    if i + 1 == n {
                        f.tap(CONFIRM);
                    }
                }
            }
            Ok(format!("{{\"taps\":{}}}", f.pending()))
        }
        "tap" => {
            let at = |k: &str, max: f64| {
                args.get(k)
                    .num()
                    .filter(|v| *v >= 0.0 && *v < max)
                    .map(|v| v as u16)
                    .ok_or_else(|| format!("{k}: on the 128 x 64 picture"))
            };
            let (x, y) = (at("x", 128.0)?, at("y", 64.0)?);
            let f = fingers(d)?;
            f.tap((x, y));
            Ok(format!("{{\"taps\":{}}}", f.pending()))
        }
        "wait" => {
            let ms = args
                .get("ms")
                .num()
                .filter(|v| (0.0..=600_000.0).contains(v));
            let ms = ms.ok_or("wait: ms, up to 600000")?;
            let f = fingers(d)?;
            f.pause(ms as u64 * 1_000_000);
            Ok(format!("{{\"taps\":{}}}", f.pending()))
        }
        "confirm" => {
            let f = fingers(d)?;
            f.tap(CONFIRM);
            Ok(format!("{{\"taps\":{}}}", f.pending()))
        }
        "hold" => {
            let f = fingers(d)?;
            hold_both(f);
            Ok(format!("{{\"taps\":{}}}", f.pending()))
        }
        "clearTaps" => {
            fingers(d)?.clear();
            // Whatever was down is lifted: a tap cut short.
            let w = d.wallet_mut();
            for (x, y) in [CONFIRM, (CONFIRM.0, 60)] {
                w.input(InputEvent::Touch { x, y, down: false });
            }
            Ok(String::from("{\"taps\":0}"))
        }
        "card" => {
            let w = d.wallet_mut();
            if w.card_slots() == 0 {
                return Err(String::from("this model has no microSD slot"));
            }
            if args.get("insert").truthy() {
                w.insert_card(0, &super::card::blank())
                    .map_err(|e| format!("{e}"))?;
            } else {
                w.eject_card(0).map_err(|e| format!("{e}"))?;
            }
            Ok(history_json(d, usize::MAX))
        }
        _ => Err(format!("unknown bitbox call {call:?}")),
    }
}

/// [`call`] with the request as JSON text, `{"call": ..., "args": {...}}`,
/// and the answer as `{"ok": ...}` or `{"error": "..."}`: the browser
/// build's one export for all of it.
pub fn call_text(d: Option<&mut Driver>, request: &[u8]) -> String {
    let r = json::parse(request).and_then(|v| {
        let c = v.get("call").str().unwrap_or("").to_string();
        call(d, &c, v.get("args"))
    });
    match r {
        Ok(v) => format!("{{\"ok\":{v}}}"),
        Err(e) => {
            let mut o = String::from("{\"error\":");
            json::string(&mut o, &e);
            o.push('}');
            o
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_without_a_wallet() {
        assert!(call_text(None, br#"{"call":"schema"}"#).starts_with("{\"ok\":{\"messages\":["));
        assert_eq!(
            call_text(None, br#"{"call":"history","args":{}}"#),
            "{\"ok\":{\"session\":false}}"
        );
        assert!(call_text(None, br#"{"call":"pair"}"#).starts_with("{\"error\":"));
    }

    #[test]
    fn sign_words_from_json() {
        let v = json::parse(
            br#"{"account":"m/84h/0h/0h","xpub":"xpubX","inputs":[{"path":"m/84h/0h/0h/0/0","amount":100000}],
                 "outputs":[{"address":"bc1q","amount":"90000"}],"change":[{"path":"m/84h/0h/0h/1/0","amount":9000}]}"#,
        )
        .unwrap();
        assert_eq!(
            sign_words(&v).unwrap().join(" "),
            "m/84h/0h/0h xpubX in m/84h/0h/0h/0/0 100000 out bc1q 90000 change m/84h/0h/0h/1/0 9000"
        );
        assert!(sign_words(&json::parse(br#"{"xpub":"x"}"#).unwrap()).is_err());
    }

    #[test]
    fn fingers_play_out_over_time() {
        let mut f = Fingers::default();
        f.tap((10, 10));
        assert_eq!(f.pending(), 2);
        hold_both(&mut f);
        assert_eq!(f.pending(), 6);
        f.clear();
        assert_eq!(f.pending(), 0);
    }
}
