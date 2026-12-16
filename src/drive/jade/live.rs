//! A Jade host session for a front end: the web UI's "Jade host" panel, over
//! the local server and in the browser alike ([`super::super::panel`]).
//!
//! The same CBOR RPC the `jade` scenario steps speak ([`super`]), but
//! without waiting: a [`Session`] is a driver attachment that sends each
//! request when the page asks and reads the replies as they arrive, while
//! the person at the page presses the device's buttons. Jade answers every
//! request with the `id` it carried, so the history names each reply after
//! its request's method.
//!
//! Calls ([`call`]):
//!
//! - `start`: attach a session (`history` from its end).
//! - `stop`: detach it.
//! - `send {method, params?}`: a request; `params` is JSON, each value
//!   becoming CBOR as itself (whole numbers as integers), except strings
//!   that start `hex:` or `b64:` (bytes) or `path:` (a BIP-32 path as an
//!   array of integers), as in the scenario syntax. `{"index": n}`.
//! - `history {from?}`: [`history_json`].
//!
//! History entries carry the request (`out`: `id`, `params`) or the reply
//! (`in`: `id` and `result`, or `error` with `code` and `message`), CBOR as
//! fields: maps as messages, arrays as repeated fields, bytes as bytes.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::Cbor;
use crate::drive::proto::{Fields, Value};
use crate::drive::trezor::{Dir, Logged};
use crate::drive::{Attachment, Driver, panel};
use crate::json::Value as Json;
use crate::wallet::Wallet;

/// The host end of Jade's RPC link, for a page.
#[derive(Debug, Default)]
pub struct Session {
    /// The last request id used.
    next: u64,
    /// Requests sent and not yet answered: id, method.
    asked: Vec<(String, String)>,
    /// What has come in and is not a whole item yet.
    rx: Vec<u8>,
    /// Virtual time since the session started.
    now_ns: u64,
    /// Every request and reply, in order.
    pub history: Vec<Logged>,
}

impl Session {
    /// Send `method` with `params` (none: no `params` member). Returns its
    /// history index.
    pub fn send(&mut self, wallet: &mut dyn Wallet, method: &str, params: Option<Cbor>) -> usize {
        self.next += 1;
        let id = self.next.to_string();
        let mut req = alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text(id.clone())),
            (Cbor::Text("method".into()), Cbor::Text(method.into())),
        ];
        let mut fields: Fields = alloc::vec![(String::from("id"), Value::Str(id.clone()))];
        if let Some(p) = params {
            fields.push((String::from("params"), to_value(&p)));
            req.push((Cbor::Text("params".into()), p));
        }
        wallet.usb_send(&Cbor::Map(req).encode());
        self.asked.push((id, method.into()));
        self.log(Dir::Out, method.into(), fields);
        self.history.len() - 1
    }

    fn log(&mut self, dir: Dir, name: String, fields: Fields) {
        self.history.push(Logged {
            dir,
            at_ns: self.now_ns,
            name,
            wire_id: 0,
            fields,
            auto: false,
        });
    }

    /// A reply: named after the request it answers.
    fn received(&mut self, v: &Cbor) {
        let id = v.get("id").map(Cbor::text).unwrap_or_default();
        let method = match self.asked.iter().position(|(i, _)| *i == id) {
            Some(n) => self.asked.remove(n).1,
            None => String::from("reply"),
        };
        let mut fields: Fields = alloc::vec![(String::from("id"), Value::Str(id))];
        match (v.get("result"), v.get("error")) {
            (Some(r), _) => fields.push((String::from("result"), to_value(r))),
            (None, Some(e)) => fields.push((String::from("error"), to_value(e))),
            _ => fields.push((String::from("message"), to_value(v))),
        }
        self.log(Dir::In, method, fields);
    }
}

impl Attachment for Session {
    fn pump(&mut self, wallet: &mut dyn Wallet) -> Result<(), String> {
        self.now_ns += 1_000_000;
        let got = wallet.usb_take();
        if got.is_empty() {
            return Ok(());
        }
        self.rx.extend_from_slice(&got);
        loop {
            match Cbor::decode(&self.rx) {
                Ok(Some((v, n))) => {
                    self.rx.drain(..n);
                    self.received(&v);
                }
                Ok(None) => break,
                Err(e) => {
                    // Not CBOR: shown as it came, and dropped.
                    let raw = core::mem::take(&mut self.rx);
                    self.log(
                        Dir::In,
                        String::from("not CBOR"),
                        alloc::vec![
                            (String::from("why"), Value::Str(e)),
                            (String::from("bytes"), Value::Bytes(raw)),
                        ],
                    );
                    break;
                }
            }
        }
        Ok(())
    }

    fn describe(&self) -> String {
        format!("Jade host session, {} requests", self.next)
    }

    fn as_any(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn as_any_ref(&self) -> Option<&dyn core::any::Any> {
        Some(self)
    }
}

/// A CBOR item as a field value: text, integers, bytes and booleans as
/// themselves, `null` as the text `null`, a map as a message (keys as
/// names), an array as a message of `[i]` fields.
pub fn to_value(v: &Cbor) -> Value {
    match v {
        Cbor::UInt(n) => i64::try_from(*n).map_or_else(|_| Value::Str(n.to_string()), Value::Int),
        Cbor::NegInt(n) => {
            i64::try_from(*n).map_or_else(|_| Value::Str(v.text()), |n| Value::Int(-1 - n))
        }
        Cbor::Bytes(b) => Value::Bytes(b.clone()),
        Cbor::Text(t) => Value::Str(t.clone()),
        Cbor::Bool(b) => Value::Bool(*b),
        Cbor::Null => Value::Str(String::from("null")),
        Cbor::Float(_) => Value::Str(v.text()),
        Cbor::Map(m) => Value::Msg(
            m.iter()
                .map(|(k, x)| {
                    let k = match k {
                        Cbor::Text(t) => t.clone(),
                        k => k.text(),
                    };
                    (k, to_value(x))
                })
                .collect(),
        ),
        Cbor::Array(a) => Value::Msg(
            a.iter()
                .enumerate()
                .map(|(i, x)| (format!("[{i}]"), to_value(x)))
                .collect(),
        ),
    }
}

/// JSON as CBOR: the module's rule for `params`.
pub fn from_json(v: &Json) -> Result<Cbor, String> {
    Ok(match v {
        Json::Null => Cbor::Null,
        Json::Bool(b) => Cbor::Bool(*b),
        Json::Num(n) => {
            if (*n as i64) as f64 != *n || n.abs() > 9.0e15 {
                return Err(format!("{n}: only whole numbers"));
            }
            let n = *n as i64;
            if n >= 0 {
                Cbor::UInt(n as u64)
            } else {
                Cbor::NegInt((-1 - n) as u64)
            }
        }
        Json::Str(s) if s.starts_with("hex:") || s.starts_with("b64:") => {
            Cbor::Bytes(panel::bytes_arg(v, "params")?)
        }
        Json::Str(s) if s.starts_with("path:") => {
            super::value(s).map_err(|e| format!("{s}: {e}"))?
        }
        Json::Str(s) => Cbor::Text(s.clone()),
        Json::Arr(a) => Cbor::Array(a.iter().map(from_json).collect::<Result<_, _>>()?),
        Json::Obj(m) => Cbor::Map(
            m.iter()
                .map(|(k, x)| Ok((Cbor::Text(k.clone()), from_json(x)?)))
                .collect::<Result<_, String>>()?,
        ),
    })
}

/// `{"session":true,"pending":n,"next":n,"entries":[...]}`: `pending`, the
/// requests not answered yet.
pub fn history_json(s: &Session, from: usize) -> String {
    panel::history_json(&format!("\"pending\":{},", s.asked.len()), &s.history, from)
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
            if d.attachment::<Session>().is_none() {
                if let Some(h) = panel::usb_holder(d) {
                    return Err(format!("{h} holds the wallet's USB; stop it first"));
                }
                d.attach(alloc::boxed::Box::new(Session::default()));
            }
            let s = d.attachment::<Session>().expect("just attached");
            Ok(history_json(s, s.history.len()))
        }
        "stop" => {
            d.detach::<Session>();
            Ok(String::from(panel::NO_SESSION))
        }
        "send" => {
            let method = args
                .get("method")
                .str()
                .filter(|m| !m.is_empty())
                .ok_or("send: no method")?
                .to_string();
            let params = match args.get("params") {
                Json::Null => None,
                p => Some(from_json(p)?),
            };
            if d.attachment::<Session>().is_none() {
                return Err(String::from("no Jade session (start one first)"));
            }
            // The session needs the wallet to send: take it out for that.
            let mut s = core::mem::take(d.attachment_mut::<Session>().expect("checked"));
            let index = s.send(d.wallet_mut(), &method, params);
            *d.attachment_mut::<Session>().expect("checked") = s;
            Ok(format!("{{\"index\":{index}}}"))
        }
        "history" => Ok(match d.attachment::<Session>() {
            Some(s) => history_json(s, panel::from_arg(args)),
            None => String::from(panel::NO_SESSION),
        }),
        _ => Err(format!("unknown jade call {call:?}")),
    }
}

/// [`call`] with the request as JSON text: the browser build's export.
pub fn call_text(d: Option<&mut Driver>, request: &[u8]) -> String {
    panel::call_text(d, request, call)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(s: &str) -> Json {
        crate::json::parse(s.as_bytes()).unwrap()
    }

    #[test]
    fn params_become_cbor() {
        let c = from_json(&j(
            r#"{"network":"mainnet","path":"path:m/84h/0h/0h","psbt":"b64:aGk=","n":-2,"t":true,"a":[1,"x"]}"#,
        ))
        .unwrap();
        assert_eq!(c.get("network"), Some(&Cbor::Text("mainnet".into())));
        assert_eq!(
            c.get("path"),
            Some(&Cbor::Array(alloc::vec![
                Cbor::UInt(0x8000_0054),
                Cbor::UInt(0x8000_0000),
                Cbor::UInt(0x8000_0000)
            ]))
        );
        assert_eq!(c.get("psbt"), Some(&Cbor::Bytes(b"hi".to_vec())));
        assert_eq!(c.get("n"), Some(&Cbor::NegInt(1)));
        assert_eq!(c.get("t"), Some(&Cbor::Bool(true)));
        assert!(from_json(&j("1.5")).is_err());
        // And back, as fields.
        match to_value(&c) {
            Value::Msg(f) => {
                assert_eq!(crate::drive::proto::get(&f, "n"), Some(&Value::Int(-2)));
                assert_eq!(
                    crate::drive::proto::get(&f, "psbt"),
                    Some(&Value::Bytes(b"hi".to_vec()))
                );
            }
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn replies_are_named_after_their_request() {
        let mut s = Session::default();
        s.asked.push(("7".into(), "get_xpub".into()));
        let reply = Cbor::Map(alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text("7".into())),
            (Cbor::Text("result".into()), Cbor::Text("xpub6...".into())),
        ]);
        s.received(&reply);
        assert_eq!(s.history[0].name, "get_xpub");
        assert_eq!(s.history[0].dir, Dir::In);
        assert!(s.asked.is_empty());
        let h = crate::json::parse(history_json(&s, 0).as_bytes()).unwrap();
        assert_eq!(h.get("pending").num(), Some(0.0));
        assert_eq!(h.get("entries").arr().len(), 1);
    }

    #[test]
    fn calls_without_a_wallet() {
        assert_eq!(
            call_text(None, br#"{"call":"history","args":{}}"#),
            "{\"ok\":{\"session\":false}}"
        );
        assert!(
            call_text(None, br#"{"call":"send","args":{"method":"x"}}"#).starts_with("{\"error\":")
        );
    }
}
