//! A ckcc host session for a front end: the web UI's "Coldcard host" panel,
//! over the local server and in the browser alike
//! ([`super::super::panel`]).
//!
//! The same [`Session`] the `ckcc` scenario steps attach (it already runs
//! by itself, pumped every millisecond, one request at a time): the page
//! queues [`Op`]s on it and reads its history back. What an operation ends
//! with goes to the session's inbox, which a scenario's `ckcc expect`
//! takes; here [`settle`] moves each outcome into the history instead (a
//! plain request's outcome is its reply, already there), so the page sees
//! the signed PSBT, the backup file, the signature.
//!
//! Calls ([`call`]):
//!
//! - `start {version?}`: a new session, and `ncry` with `version` (1, 2 or
//!   3; absent or `null`: stay in the clear). A session already attached is
//!   replaced: the device knows nothing of its link after a restore.
//! - `stop`.
//! - `send {op, ...}`: queue one operation. `op` is `raw` (`opcode`, four
//!   letters, and `arg`: `hex:...` or text), `xpub` (`path`), `addr` (`path`,
//!   `format`: p2pkh, p2wpkh, p2sh-p2wpkh, p2tr), `msg` (`path`, `format`,
//!   `text`), `psbt` (`psbt`: Base64 or hex, `finalize`), `mitm`,
//!   `passphrase` (`text`), `backup`. `{"index": n}`.
//! - `history {from?}`: `{"session":true,"encrypted":b,"idle":b,"xfp":s|null,
//!   "next":n,"entries":[...]}`.

use alloc::format;
use alloc::string::{String, ToString};

use super::{Op, Session, addr_format};
use crate::drive::proto::{self, Value};
use crate::drive::trezor::Dir;
use crate::drive::{Driver, panel};
use crate::json::Value as Json;

/// Move what finished operations ended with into the history: each one
/// that is not the reply already recorded last.
pub fn settle(s: &mut Session) {
    while let Some(o) = s.take() {
        let same = s
            .history
            .last()
            .is_some_and(|h| h.dir == Dir::In && h.name == o.name && h.fields == o.fields);
        if !same {
            s.history.push(o);
        }
    }
}

/// `history {from}` of a session (settled first).
pub fn history_json(s: &mut Session, from: usize) -> String {
    settle(s);
    let mut state = format!(
        "\"encrypted\":{},\"idle\":{},\"xfp\":",
        s.encrypted(),
        s.idle()
    );
    match &s.identity {
        Some(id) => crate::json::string(&mut state, &id.xfp),
        None => state.push_str("null"),
    }
    state.push(',');
    panel::history_json(&state, &s.history, from)
}

/// The operation a `send` asks for.
fn op(args: &Json) -> Result<Op, String> {
    let s = |k: &str| {
        args.get(k)
            .str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{k}: missing"))
    };
    let format = || {
        let f = s("format")?;
        addr_format(f).ok_or_else(|| format!("format: p2pkh, p2wpkh, p2sh-p2wpkh or p2tr, not {f}"))
    };
    Ok(match args.get("op").str().unwrap_or("") {
        "raw" => {
            let code = s("opcode")?;
            if code.len() != 4 || !code.is_ascii() {
                return Err(String::from("opcode: four letters (vers, blkc, ...)"));
            }
            let mut r = code.as_bytes().to_vec();
            if let Json::Str(_) = args.get("arg") {
                r.extend(panel::bytes_arg(args.get("arg"), "arg")?);
            }
            Op::Raw(r)
        }
        "xpub" => Op::Xpub(s("path")?.to_string()),
        "addr" => Op::Show(format()?, s("path")?.to_string()),
        "msg" => Op::SignMessage(
            format()?,
            s("path")?.to_string(),
            args.get("text").str().unwrap_or("").as_bytes().to_vec(),
        ),
        "psbt" => {
            let text = s("psbt")?;
            let psbt = crate::drive::btc::psbt::decode_file(text.as_bytes())
                .map_err(|e| format!("psbt: {e}"))?;
            Op::SignPsbt(psbt, u32::from(args.get("finalize").truthy()))
        }
        "mitm" => Op::Mitm,
        "passphrase" => Op::Passphrase(args.get("text").str().unwrap_or("").to_string()),
        "backup" => Op::Backup,
        o => return Err(format!("unknown ckcc op {o:?}")),
    })
}

/// Answer one front-end call on the interactive wallet's driver (`None`
/// while no wallet runs): the module's calls.
pub fn call(d: Option<&mut Driver>, call: &str, args: &Json) -> Result<String, String> {
    let Some(d) = d else {
        return match call {
            "history" | "stop" => Ok(String::from(panel::NO_SESSION)),
            _ => Err(String::from("no wallet is running")),
        };
    };
    match call {
        "start" => {
            let v = match args.get("version") {
                Json::Null => None,
                Json::Num(n) if [1.0, 2.0, 3.0].contains(n) => Some(*n as u32),
                _ => return Err(String::from("version: 1, 2, 3 or null")),
            };
            d.detach::<Session>();
            if let Some(h) = panel::usb_holder(d) {
                return Err(format!("{h} holds the wallet's USB; stop it first"));
            }
            let mut s = Session::new();
            if let Some(v) = v {
                s.queue(Op::Encrypt(v));
            }
            d.attach(alloc::boxed::Box::new(s));
            let s = d.attachment_mut::<Session>().expect("just attached");
            Ok(history_json(s, 0))
        }
        "stop" => {
            d.detach::<Session>();
            Ok(String::from(panel::NO_SESSION))
        }
        "send" => {
            let op = op(args)?;
            let s = d
                .attachment_mut::<Session>()
                .ok_or("no ckcc session (start one first)")?;
            settle(s);
            let index = s.history.len();
            s.queue(op);
            Ok(format!("{{\"index\":{index}}}"))
        }
        "history" => Ok(match d.attachment_mut::<Session>() {
            Some(s) => history_json(s, panel::from_arg(args)),
            None => String::from(panel::NO_SESSION),
        }),
        _ => Err(format!("unknown ckcc call {call:?}")),
    }
}

/// [`call`] with the request as JSON text: the browser build's export.
pub fn call_text(d: Option<&mut Driver>, request: &[u8]) -> String {
    panel::call_text(d, request, call)
}

/// A field of an entry as text, for tests and logs.
pub fn field_text(fields: &proto::Fields, k: &str) -> Option<String> {
    proto::get(fields, k).map(Value::text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> Json {
        crate::json::parse(s.as_bytes()).unwrap()
    }

    #[test]
    fn operations_from_json() {
        assert!(
            matches!(op(&j(r#"{"op":"xpub","path":"m/84h/0h/0h"}"#)), Ok(Op::Xpub(p)) if p == "m/84h/0h/0h")
        );
        assert!(matches!(
            op(&j(
                r#"{"op":"addr","path":"m/84h/0h/0h/0/0","format":"p2wpkh"}"#
            )),
            Ok(Op::Show(0x07, _))
        ));
        assert!(
            matches!(op(&j(r#"{"op":"raw","opcode":"vers"}"#)), Ok(Op::Raw(r)) if r == b"vers")
        );
        assert!(
            matches!(op(&j(r#"{"op":"raw","opcode":"ping","arg":"hex:0102"}"#)), Ok(Op::Raw(r)) if r == b"ping\x01\x02")
        );
        assert!(matches!(op(&j(r#"{"op":"backup"}"#)), Ok(Op::Backup)));
        assert!(op(&j(r#"{"op":"addr","path":"m/0","format":"nope"}"#)).is_err());
        assert!(op(&j(r#"{"op":"psbt","psbt":"bm90IGEgcHNidA=="}"#)).is_err());
        assert!(op(&j(r#"{"op":"zzz"}"#)).is_err());
    }

    #[test]
    fn outcomes_join_the_history_once() {
        use crate::drive::trezor::Logged;
        let mut s = Session::new();
        let l = |name: &str| Logged {
            dir: Dir::In,
            at_ns: 0,
            name: name.into(),
            wire_id: 0,
            fields: alloc::vec![("text".into(), Value::Str("x".into()))],
            auto: false,
        };
        s.history.push(l("asci"));
        s.inbox.push_back(l("asci"));
        s.inbox.push_back(l("psbt"));
        settle(&mut s);
        let names: alloc::vec::Vec<_> = s.history.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["asci", "psbt"]);
    }

    #[test]
    fn calls_without_a_wallet() {
        assert_eq!(
            call_text(None, br#"{"call":"history","args":{}}"#),
            "{\"ok\":{\"session\":false}}"
        );
    }
}
