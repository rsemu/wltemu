//! An LNbits (Bowser) host session for a front end: the web UI's "LNbits
//! host" panel, over the local server and in the browser alike
//! ([`super::super::panel`]).
//!
//! The serial protocol the `lnbits` scenario steps speak ([`super`]), but
//! without waiting: a [`Session`] is a driver attachment that sends a line
//! when the page asks and reads the device's lines as they arrive (opened
//! when they are session lines), while the person at the page presses the
//! device's buttons. Pairing and the PSBT transfer, which wait on the
//! device's answers, run as small state machines in [`Session::pump`].
//!
//! Calls ([`call`]):
//!
//! - `start`, `stop`: attach or detach a session.
//! - `pair`: `/pair` with the host's key; once the device answers with its
//!   own, the session is paired and `code` (in `history`) is the code the
//!   device shows, to be compared.
//! - `send {line}`: one command line, sealed once paired (but `/ping`,
//!   `/pair`, `/check-pairing`).
//! - `psbt {network, psbt}`: a PSBT (Base64) as `/psbt-begin`, 64-character
//!   `/psbt-chunk`s, each acknowledgement awaited, and `/psbt-commit`; the
//!   device then reviews it, and `/sign` asks it to sign.
//! - `history {from?}`: `{"session":true,"paired":b,"code":s|null,
//!   "busy":s|null,"next":n,"entries":[...]}` (`busy`: what the session is
//!   waiting for, a pairing or a transfer).
//!
//! History entries are lines: the command as the name, `args` the rest of
//! the line, `sealed` whether it went or came encrypted.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{CHUNK, crypto, plain};
use crate::drive::proto::{Fields, Value};
use crate::drive::trezor::{Dir, Logged};
use crate::drive::{Attachment, Driver, panel};
use crate::json::Value as Json;
use crate::wallet::Wallet;

/// What the session waits for, by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Busy {
    /// `/pair 0 <key>` after our `/pair`.
    Pair,
    /// The acknowledgement of `/psbt-begin` (chunk `None`) or of chunk `n`,
    /// with the rest to send.
    Psbt {
        chunks: Vec<String>,
        acked: Option<usize>,
    },
}

/// The host end of Bowser's serial link, for a page.
#[derive(Debug, Default)]
pub struct Session {
    /// The AES-256 key once paired.
    key: Option<[u8; 32]>,
    /// The code the device shows for it.
    code: Option<String>,
    /// IVs used (the next one's counter).
    ivs: u64,
    /// Bytes not yet a whole line.
    rx: Vec<u8>,
    /// Lines to send at the next pump.
    tx: Vec<String>,
    busy: Option<Busy>,
    now_ns: u64,
    /// Every line both ways, in order.
    pub history: Vec<Logged>,
}

impl Session {
    fn log(&mut self, dir: Dir, line: &str, sealed: bool, auto: bool) {
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        let mut fields: Fields = alloc::vec![(String::from("args"), Value::Str(args.into()))];
        if sealed {
            fields.push((String::from("sealed"), Value::Bool(true)));
        }
        self.history.push(Logged {
            dir,
            at_ns: self.now_ns,
            name: name.into(),
            wire_id: 0,
            fields,
            auto,
        });
    }

    fn note(&mut self, what: &str) {
        self.history.push(Logged {
            dir: Dir::In,
            at_ns: self.now_ns,
            name: String::from("host"),
            wire_id: 0,
            fields: alloc::vec![(String::from("note"), Value::Str(what.into()))],
            auto: true,
        });
    }

    /// Queue `line` (sent sealed once paired, unless it is one Bowser takes
    /// in the clear); `auto` marks a line the session sends by itself.
    fn queue(&mut self, line: &str, auto: bool) {
        let command = line.split(' ').next().unwrap_or("");
        let sealed = self.key.is_some() && !plain(command);
        self.log(Dir::Out, line, sealed, auto);
        let wire = match self.key {
            Some(key) if sealed => {
                self.ivs += 1;
                crypto::encrypt(&key, &crypto::iv(self.ivs), line)
            }
            _ => line.to_string(),
        };
        self.tx.push(wire);
    }

    /// Pair: `/pair <host key>`; the device's answer completes it.
    pub fn pair(&mut self) {
        let (_, public) = crypto::host_key();
        self.key = None;
        self.code = None;
        self.busy = Some(Busy::Pair);
        self.queue(
            &format!("/pair {}", crate::drive::proto::hex(&public)),
            false,
        );
    }

    /// Send a PSBT (Base64) for `network`.
    pub fn psbt(&mut self, network: &str, base64: &str) -> Result<(), String> {
        if self.busy.is_some() {
            return Err(String::from("busy: a pairing or a transfer is under way"));
        }
        let b64: String = base64.chars().filter(|c| !c.is_whitespace()).collect();
        if b64.is_empty() || panel::unbase64(&b64).is_none() {
            return Err(String::from("psbt: Base64"));
        }
        let chunks: Vec<String> = b64
            .as_bytes()
            .chunks(CHUNK)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect();
        self.busy = Some(Busy::Psbt {
            chunks,
            acked: None,
        });
        self.queue(&format!("/psbt-begin {network} {}", b64.len()), false);
        Ok(())
    }

    /// A whole line from the device.
    fn line(&mut self, text: String) {
        let (line, sealed) = match &self.key {
            Some(key) if !text.starts_with('/') => match crypto::decrypt(key, &text) {
                Some(m) => (m, true),
                None => (text, false),
            },
            _ => (text, false),
        };
        self.log(Dir::In, &line, sealed, false);
        let mut words = line.split(' ');
        let command = words.next().unwrap_or("");
        let rest: Vec<&str> = words.collect();
        match (self.busy.take(), command) {
            // Any `/pair 0 <key>` the device sends is the secret it now
            // holds with our (fixed) host key: one answering a `/pair`
            // sent twice included, or the second would leave the session
            // on a key the device has dropped.
            (was, "/pair") => match rest.as_slice() {
                ["0", theirs] => {
                    let (secret, _) = crypto::host_key();
                    let shared = crate::drive::proto::unhex(theirs)
                        .and_then(|b| <[u8; 64]>::try_from(b).ok())
                        .and_then(|xy| crypto::ecdh(&secret, &xy));
                    match shared {
                        Some(k) => {
                            let code = crypto::sha256_hex(crate::drive::proto::hex(&k).as_bytes());
                            let code = code[..5].to_ascii_uppercase();
                            self.key = Some(k);
                            self.note(&format!(
                                "paired: the device shows Code: {code}; compare it"
                            ));
                            self.code = Some(code);
                        }
                        None => self.note("pairing failed: not a public key in /pair"),
                    }
                }
                _ if was == Some(Busy::Pair) => self.note("pairing refused"),
                _ => self.busy = was,
            },
            (Some(Busy::Psbt { chunks, acked }), c @ ("/psbt-begin" | "/psbt-chunk")) => {
                let want = acked.map_or(0, |n| n + 1);
                let ok = match (c, rest.as_slice()) {
                    ("/psbt-begin", ["1", n, ..]) => {
                        acked.is_none() && *n == chunks.len().to_string()
                    }
                    ("/psbt-chunk", ["1", i, ..]) => {
                        acked.is_some() && *i == (want - 1).to_string()
                    }
                    _ => false,
                };
                if !ok {
                    self.note(&format!("transfer stopped: {line}"));
                    return;
                }
                let next = if c == "/psbt-begin" { 0 } else { want };
                match chunks.get(next).cloned() {
                    Some(chunk) => {
                        self.queue(&format!("/psbt-chunk {next} {chunk}"), true);
                        self.busy = Some(Busy::Psbt {
                            chunks,
                            acked: Some(next),
                        });
                    }
                    None => {
                        self.queue("/psbt-commit", true);
                        self.note(&format!(
                            "the PSBT is over ({} chunks): review it on the device, then /sign",
                            chunks.len()
                        ));
                    }
                }
            }
            (b, _) => self.busy = b,
        }
    }

    fn state(&self) -> String {
        let mut o = format!("\"paired\":{},\"code\":", self.key.is_some());
        match &self.code {
            Some(c) => crate::json::string(&mut o, c),
            None => o.push_str("null"),
        }
        o.push_str(",\"busy\":");
        match &self.busy {
            Some(Busy::Pair) => o.push_str("\"pairing\""),
            Some(Busy::Psbt { chunks, acked }) => o.push_str(&format!(
                "\"PSBT chunk {} of {}\"",
                acked.map_or(0, |n| n + 1),
                chunks.len()
            )),
            None => o.push_str("null"),
        }
        o.push(',');
        o
    }
}

impl Attachment for Session {
    fn pump(&mut self, wallet: &mut dyn Wallet) -> Result<(), String> {
        self.now_ns += 1_000_000;
        for l in core::mem::take(&mut self.tx) {
            let mut b = l.into_bytes();
            b.push(b'\n');
            wallet.usb_send(&b);
        }
        let got = wallet.usb_take();
        if got.is_empty() {
            return Ok(());
        }
        self.rx.extend_from_slice(&got);
        while let Some(n) = self.rx.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = self.rx.drain(..=n).collect();
            let text = String::from_utf8_lossy(&raw).trim().to_string();
            if !text.is_empty() {
                self.line(text);
            }
        }
        Ok(())
    }

    fn describe(&self) -> String {
        format!(
            "LNbits host session, {}",
            if self.key.is_some() {
                "paired"
            } else {
                "in the clear"
            }
        )
    }

    fn as_any(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn as_any_ref(&self) -> Option<&dyn core::any::Any> {
        Some(self)
    }
}

/// `history {from}` of a session.
pub fn history_json(s: &Session, from: usize) -> String {
    panel::history_json(&s.state(), &s.history, from)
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
    if call == "start" {
        if d.attachment::<Session>().is_none() {
            if let Some(h) = panel::usb_holder(d) {
                return Err(format!("{h} holds the wallet's USB; stop it first"));
            }
            d.attach(alloc::boxed::Box::new(Session::default()));
        }
        let s = d.attachment::<Session>().expect("just attached");
        return Ok(history_json(s, s.history.len()));
    }
    if call == "stop" {
        d.detach::<Session>();
        return Ok(String::from(panel::NO_SESSION));
    }
    if call == "history" {
        return Ok(match d.attachment::<Session>() {
            Some(s) => history_json(s, panel::from_arg(args)),
            None => String::from(panel::NO_SESSION),
        });
    }
    let s = d
        .attachment_mut::<Session>()
        .ok_or("no LNbits session (start one first)")?;
    let index = s.history.len();
    match call {
        "pair" => s.pair(),
        "send" => {
            let line = args.get("line").str().unwrap_or("").trim();
            if !line.starts_with('/') {
                return Err(String::from("send: a command line, /command [args]"));
            }
            if line.contains('\n') {
                return Err(String::from("send: one line"));
            }
            s.queue(line, false);
        }
        "psbt" => {
            let network = args.get("network").str().unwrap_or("Mainnet");
            let psbt = args.get("psbt").str().ok_or("psbt: the PSBT, in Base64")?;
            s.psbt(network, psbt)?;
        }
        _ => return Err(format!("unknown lnbits call {call:?}")),
    }
    Ok(format!("{{\"index\":{index}}}"))
}

/// [`call`] with the request as JSON text: the browser build's export.
pub fn call_text(d: Option<&mut Driver>, request: &[u8]) -> String {
    panel::call_text(d, request, call)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transfer_waits_for_each_acknowledgement() {
        let mut s = Session::default();
        let b64 = "A".repeat(150);
        s.psbt("Mainnet", &b64).unwrap();
        assert_eq!(s.tx, ["/psbt-begin Mainnet 150"]);
        s.tx.clear();
        s.line("/psbt-begin 1 3".into());
        assert_eq!(s.tx.len(), 1);
        assert!(s.tx[0].starts_with("/psbt-chunk 0 AAAA"));
        s.tx.clear();
        s.line("/psbt-chunk 1 0".into());
        assert!(s.tx[0].starts_with("/psbt-chunk 1 "));
        s.tx.clear();
        s.line("/psbt-chunk 1 1".into());
        assert!(s.tx[0].starts_with("/psbt-chunk 2 "));
        s.tx.clear();
        s.line("/psbt-chunk 1 2".into());
        assert_eq!(s.tx, ["/psbt-commit"]);
        assert!(s.busy.is_none());
        // A refusal stops it.
        s.psbt("Mainnet", &b64).unwrap();
        s.line("/psbt-begin 0".into());
        assert!(s.busy.is_none());
        assert!(s.history.last().unwrap().name == "host");
    }

    #[test]
    fn pairing_takes_the_device_key() {
        use purecrypto::ec::secp256k1::{ProjectivePoint, Scalar};
        let mut s = Session::default();
        s.pair();
        assert!(s.tx[0].starts_with("/pair "));
        let mut b = [0u8; 32];
        b[31] = 9;
        let p = ProjectivePoint::mul_generator(&Scalar::from_bytes_be(&b).unwrap())
            .to_affine()
            .unwrap();
        let mut xy = [0u8; 64];
        xy[..32].copy_from_slice(&p.x_bytes());
        xy[32..].copy_from_slice(&p.y_bytes());
        s.line(format!("/pair 0 {}", crate::drive::proto::hex(&xy)));
        assert!(s.key.is_some());
        assert_eq!(s.code.as_ref().map(String::len), Some(5));
        // A second answer (a `/pair` sent twice) re-keys the session.
        let first = s.key;
        b[31] = 10;
        let p2 = ProjectivePoint::mul_generator(&Scalar::from_bytes_be(&b).unwrap())
            .to_affine()
            .unwrap();
        xy[..32].copy_from_slice(&p2.x_bytes());
        xy[32..].copy_from_slice(&p2.y_bytes());
        s.line(format!("/pair 0 {}", crate::drive::proto::hex(&xy)));
        assert!(s.key.is_some() && s.key != first);
        // Session lines now go sealed, and come back opened.
        s.tx.clear();
        s.queue("/xpub Mainnet m/84'/0'/0'", false);
        assert!(!s.tx[0].starts_with('/'));
        let key = s.key.unwrap();
        s.line(crypto::encrypt(
            &key,
            &crypto::iv(99),
            "/xpub 1 xpub6abc 73c5da0a",
        ));
        let last = s.history.last().unwrap();
        assert_eq!(last.name, "/xpub");
        assert_eq!(
            crate::drive::proto::get(&last.fields, "sealed"),
            Some(&Value::Bool(true))
        );
    }
}
