//! Blockstream Jade's host protocol, spoken natively: CBOR RPC on its
//! serial link (docs/wallets/jade.md, *The host link*).
//!
//! Jade (`Blockstream/Jade`, MIT; its `jadepy/jade.py` client) takes one
//! CBOR map per request, `{"id": text, "method": text, "params": ...}`,
//! and answers each with `{"id": text, "result": ...}` or `{"id": text,
//! "error": {"code": int, "message": text, ...}}`, back to back on the
//! link with no other framing. CBOR is RFC 8949; Jade sends and takes
//! definite lengths only.
//!
//! A scenario's steps:
//!
//! ```text
//! jade send METHOD [key=value ...]     a request (`id` counts up from 1)
//! jade expect [ok|error] [k=v ...] [within <time>]
//!                                      the next reply, a result or an error,
//!                                      with those fields (default limit 60 s);
//!                                      `$JADE` is the result as text
//! ```
//!
//! A `key=value` is `true`, `false`, an integer, `hex:..` or `b64:..`
//! (bytes), `path:m/84h/0h/0h` (a BIP-32 path as an array of integers), or
//! text. `$JADE` and the checks' values are text: bytes as Base64 (a PSBT,
//! as `btc psbt` takes it), integers in decimal.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{DriveError, Driver};

/// A CBOR data item, as much of RFC 8949 as Jade uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cbor {
    /// Major type 0.
    UInt(u64),
    /// Major type 1: `-1 - n`.
    NegInt(u64),
    /// Major type 2.
    Bytes(Vec<u8>),
    /// Major type 3.
    Text(String),
    /// Major type 4.
    Array(Vec<Cbor>),
    /// Major type 5, in the order sent.
    Map(Vec<(Cbor, Cbor)>),
    /// `false` / `true`.
    Bool(bool),
    /// `null` (and `undefined`).
    Null,
    /// A float, kept as its bits (Jade sends none we read).
    Float(u64),
}

impl Cbor {
    /// The value under text key `k` of a map.
    pub fn get(&self, k: &str) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m
                .iter()
                .find(|(key, _)| matches!(key, Cbor::Text(t) if t == k))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// As text: text itself, bytes in Base64, numbers in decimal, `true`
    /// and `false`, `null`; arrays and maps as `[a, b]` and `{k: v}`.
    pub fn text(&self) -> String {
        match self {
            Cbor::UInt(n) => n.to_string(),
            Cbor::NegInt(n) => format!("-{}", u128::from(*n) + 1),
            Cbor::Bytes(b) => base64(b),
            Cbor::Text(t) => t.clone(),
            Cbor::Array(a) => format!(
                "[{}]",
                a.iter().map(Cbor::text).collect::<Vec<_>>().join(", ")
            ),
            Cbor::Map(m) => format!(
                "{{{}}}",
                m.iter()
                    .map(|(k, v)| format!("{}: {}", k.text(), v.text()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Cbor::Bool(b) => b.to_string(),
            Cbor::Null => "null".into(),
            Cbor::Float(bits) => format!("float:{bits:#x}"),
        }
    }

    /// The item's encoding.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }

    fn encode_into(&self, out: &mut Vec<u8>) {
        fn head(out: &mut Vec<u8>, major: u8, n: u64) {
            let m = major << 5;
            match n {
                0..=23 => out.push(m | n as u8),
                24..=0xff => out.extend_from_slice(&[m | 24, n as u8]),
                0x100..=0xffff => {
                    out.push(m | 25);
                    out.extend_from_slice(&(n as u16).to_be_bytes());
                }
                0x1_0000..=0xffff_ffff => {
                    out.push(m | 26);
                    out.extend_from_slice(&(n as u32).to_be_bytes());
                }
                _ => {
                    out.push(m | 27);
                    out.extend_from_slice(&n.to_be_bytes());
                }
            }
        }
        match self {
            Cbor::UInt(n) => head(out, 0, *n),
            Cbor::NegInt(n) => head(out, 1, *n),
            Cbor::Bytes(b) => {
                head(out, 2, b.len() as u64);
                out.extend_from_slice(b);
            }
            Cbor::Text(t) => {
                head(out, 3, t.len() as u64);
                out.extend_from_slice(t.as_bytes());
            }
            Cbor::Array(a) => {
                head(out, 4, a.len() as u64);
                for v in a {
                    v.encode_into(out);
                }
            }
            Cbor::Map(m) => {
                head(out, 5, m.len() as u64);
                for (k, v) in m {
                    k.encode_into(out);
                    v.encode_into(out);
                }
            }
            Cbor::Bool(b) => out.push(0xf4 | u8::from(*b)),
            Cbor::Null => out.push(0xf6),
            Cbor::Float(bits) => {
                out.push(0xfb);
                out.extend_from_slice(&bits.to_be_bytes());
            }
        }
    }

    /// One item from the front of `b`: `Ok(Some((item, length)))`,
    /// `Ok(None)` when `b` ends before the item does, an error for what is
    /// not well-formed CBOR this decoder takes.
    pub fn decode(b: &[u8]) -> Result<Option<(Cbor, usize)>, String> {
        let mut at = 0;
        match decode_at(b, &mut at, 0) {
            Ok(v) => Ok(Some((v, at))),
            Err(Short) => Ok(None),
            Err(Bad(e)) => Err(e),
        }
    }
}

enum Fail {
    Short,
    Bad(String),
}
use Fail::{Bad, Short};

fn decode_at(b: &[u8], at: &mut usize, depth: u32) -> Result<Cbor, Fail> {
    if depth > 32 {
        return Err(Bad("CBOR nested too deep".into()));
    }
    let first = *b.get(*at).ok_or(Short)?;
    *at += 1;
    let (major, info) = (first >> 5, first & 0x1f);
    let mut arg = |info: u8| -> Result<u64, Fail> {
        let n = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => 1,
            25 => 2,
            26 => 4,
            27 => 8,
            _ => return Err(Bad(format!("CBOR: additional info {info} not taken"))),
        };
        let s = b.get(*at..*at + n).ok_or(Short)?;
        *at += n;
        Ok(s.iter().fold(0u64, |v, &x| v << 8 | u64::from(x)))
    };
    Ok(match major {
        0 => Cbor::UInt(arg(info)?),
        1 => Cbor::NegInt(arg(info)?),
        2 | 3 => {
            let n = arg(info)? as usize;
            let s = b.get(*at..at.checked_add(n).ok_or(Short)?).ok_or(Short)?;
            *at += n;
            if major == 2 {
                Cbor::Bytes(s.to_vec())
            } else {
                Cbor::Text(
                    core::str::from_utf8(s)
                        .map_err(|_| Bad("CBOR: text is not UTF-8".into()))?
                        .into(),
                )
            }
        }
        4 => {
            let n = arg(info)?;
            let mut v = Vec::new();
            for _ in 0..n {
                v.push(decode_at(b, at, depth + 1)?);
            }
            Cbor::Array(v)
        }
        5 => {
            let n = arg(info)?;
            let mut v = Vec::new();
            for _ in 0..n {
                let k = decode_at(b, at, depth + 1)?;
                v.push((k, decode_at(b, at, depth + 1)?));
            }
            Cbor::Map(v)
        }
        6 => {
            arg(info)?;
            decode_at(b, at, depth + 1)?
        }
        _ => match info {
            20 => Cbor::Bool(false),
            21 => Cbor::Bool(true),
            22 | 23 => Cbor::Null,
            25..=27 => Cbor::Float(arg(info)?),
            _ => return Err(Bad(format!("CBOR: simple value {info} not taken"))),
        },
    })
}

/// A `jade` step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `jade send METHOD [key=value ...]`.
    Send(String, Vec<String>),
    /// `jade expect [ok|error] [key=value ...] [within <time>]`: `true`
    /// for a result, `false` for an error.
    Expect(bool, Vec<String>, u64),
}

/// Parse a `jade ...` line's words (`w[0]` is `jade`).
pub fn parse(w: &[String], dur: &dyn Fn(&str) -> Result<u64, String>) -> Result<Step, String> {
    match w.get(1).map(String::as_str) {
        Some("send") => {
            let m = w
                .get(2)
                .ok_or("jade send wants METHOD [key=value ...]")?
                .clone();
            Ok(Step::Send(m, w[3..].to_vec()))
        }
        Some("expect") => {
            let mut rest = &w[2..];
            let mut limit = 60_000_000_000;
            if let [head @ .., kw, t] = rest
                && kw == "within"
            {
                limit = dur(t)?;
                rest = head;
            }
            let ok = match rest.first().map(String::as_str) {
                Some("error") => {
                    rest = &rest[1..];
                    false
                }
                Some("ok") => {
                    rest = &rest[1..];
                    true
                }
                _ => true,
            };
            if let Some(bad) = rest.iter().find(|a| !a.contains('=')) {
                return Err(format!("jade expect: {bad:?} is not key=value"));
            }
            Ok(Step::Expect(ok, rest.to_vec(), limit))
        }
        _ => Err("jade wants `send METHOD [key=value ...]` or `expect [ok|error] [key=value ...] [within <time>]`".into()),
    }
}

/// The host side of the link: the next request id and what has come back
/// that no step took yet.
#[derive(Debug, Default)]
pub struct Host {
    next: u64,
    rx: Vec<u8>,
}

impl Host {
    /// Send a request: `params` from the `key=value` words (none: no
    /// `params` at all). Returns the request's encoding, for the log.
    pub fn send(
        &mut self,
        d: &mut Driver,
        method: &str,
        args: &[String],
    ) -> Result<Vec<u8>, DriveError> {
        self.next += 1;
        let mut req = alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text(self.next.to_string())),
            (Cbor::Text("method".into()), Cbor::Text(method.into())),
        ];
        if !args.is_empty() {
            let mut params = Vec::new();
            for a in args {
                let (k, v) = a.split_once('=').ok_or_else(|| DriveError::Failed {
                    what: "jade send METHOD key=value ...".into(),
                    seen: a.clone(),
                })?;
                params.push((Cbor::Text(k.into()), value(v)?));
            }
            req.push((Cbor::Text("params".into()), Cbor::Map(params)));
        }
        let bytes = Cbor::Map(req).encode();
        d.wallet_mut().usb_send(&bytes);
        Ok(bytes)
    }

    /// Run until the next reply has come in whole (polled every `poll`
    /// ns), at most `limit` ns.
    pub fn reply(&mut self, d: &mut Driver, limit: u64) -> Result<Cbor, DriveError> {
        let start = d.now_ns();
        loop {
            self.rx.extend_from_slice(&d.wallet_mut().usb_take());
            match Cbor::decode(&self.rx) {
                Ok(Some((v, n))) => {
                    self.rx.drain(..n);
                    return Ok(v);
                }
                Ok(None) => {}
                Err(e) => {
                    let seen = format!("{e}: {}", super::proto::hex(&self.rx));
                    self.rx.clear();
                    return Err(DriveError::Failed {
                        what: "a CBOR reply from Jade".into(),
                        seen,
                    });
                }
            }
            if d.now_ns() - start >= limit {
                return Err(DriveError::Timeout {
                    what: "a reply from Jade".into(),
                    waited_ns: d.now_ns() - start,
                    seen: d.describe(),
                });
            }
            d.run(d.poll_ns)?;
        }
    }
}

/// A `key=value`'s value.
fn value(v: &str) -> Result<Cbor, DriveError> {
    let bad = |what: &str| DriveError::Failed {
        what: what.into(),
        seen: v.into(),
    };
    Ok(if v == "true" || v == "false" {
        Cbor::Bool(v == "true")
    } else if let Some(h) = v.strip_prefix("hex:") {
        Cbor::Bytes(super::proto::unhex(h).ok_or_else(|| bad("hex:BYTES"))?)
    } else if let Some(b) = v.strip_prefix("b64:") {
        Cbor::Bytes(unbase64(b).ok_or_else(|| bad("b64:BASE64"))?)
    } else if let Some(p) = v.strip_prefix("path:") {
        Cbor::Array(
            bip32_path(p)
                .ok_or_else(|| bad("path:m/84h/0h/0h"))?
                .into_iter()
                .map(|n| Cbor::UInt(u64::from(n)))
                .collect(),
        )
    } else if let Ok(n) = v.parse::<u64>() {
        Cbor::UInt(n)
    } else {
        Cbor::Text(v.into())
    })
}

/// `m/84h/0'/0` as its indices (hardened ones with bit 31 set).
fn bip32_path(p: &str) -> Option<Vec<u32>> {
    let mut parts = p.split('/');
    if parts.next()? != "m" {
        return None;
    }
    parts
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (n, h) = match s.strip_suffix(['h', 'H', '\'']) {
                Some(n) => (n, 0x8000_0000),
                None => (s, 0),
            };
            let n: u32 = n.parse().ok()?;
            (n < 0x8000_0000).then_some(n | h)
        })
        .collect()
}

/// Base64 (RFC 4648, padded).
pub(crate) fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

/// Base64 back to bytes (padding optional, no whitespace).
fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Check a reply against `jade expect`'s want: a result (`ok`) or an
/// error, each `key=value` a field of the result (or of the error) whose
/// text is `value` (`=value` alone: the result itself). On success, the
/// text `$JADE` takes.
pub fn check(reply: &Cbor, ok: bool, args: &[String]) -> Result<String, DriveError> {
    let shown = reply.text();
    let fail = |what: String| DriveError::Failed {
        what,
        seen: shown.clone(),
    };
    let body = match (reply.get("result"), reply.get("error")) {
        (Some(r), _) if ok => r,
        (_, Some(e)) if !ok => e,
        _ => {
            return Err(fail(if ok {
                "a result from Jade".into()
            } else {
                "an error from Jade".into()
            }));
        }
    };
    for a in args {
        let (k, v) = a.split_once('=').unwrap_or((a, ""));
        let got = if k.is_empty() {
            Some(body.text())
        } else {
            body.get(k).map(Cbor::text)
        };
        if got.as_deref() != Some(v) {
            return Err(fail(format!("jade expect {k}={v}")));
        }
    }
    Ok(body.text())
}

pub mod live;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cbor_round_trips() {
        let v = Cbor::Map(alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text("1".into())),
            (
                Cbor::Text("method".into()),
                Cbor::Text("get_version_info".into())
            ),
            (
                Cbor::Text("params".into()),
                Cbor::Map(alloc::vec![
                    (Cbor::Text("n".into()), Cbor::UInt(70000)),
                    (Cbor::Text("b".into()), Cbor::Bytes(alloc::vec![1, 2, 3])),
                    (Cbor::Text("t".into()), Cbor::Bool(true)),
                    (
                        Cbor::Text("p".into()),
                        Cbor::Array(alloc::vec![Cbor::UInt(0x8000_0054)])
                    ),
                ])
            ),
        ]);
        let e = v.encode();
        // RFC 8949 Appendix A: a2 for a two... here three pairs.
        assert_eq!(e[0], 0xa3);
        assert_eq!(Cbor::decode(&e).unwrap(), Some((v.clone(), e.len())));
        assert_eq!(Cbor::decode(&e[..e.len() - 1]).unwrap(), None);
        assert_eq!(
            v.get("method").map(Cbor::text).as_deref(),
            Some("get_version_info")
        );
    }

    #[test]
    fn rfc8949_examples() {
        // Appendix A.
        assert_eq!(
            Cbor::UInt(1_000_000).encode(),
            [0x1a, 0x00, 0x0f, 0x42, 0x40]
        );
        assert_eq!(Cbor::NegInt(99).encode(), [0x38, 0x63]);
        assert_eq!(Cbor::NegInt(99).text(), "-100");
        assert_eq!(
            Cbor::decode(&[0x64, 0x49, 0x45, 0x54, 0x46]).unwrap(),
            Some((Cbor::Text("IETF".into()), 5))
        );
    }

    #[test]
    fn values_and_checks() {
        assert_eq!(
            value("path:m/84h/0'/1").unwrap(),
            Cbor::Array(alloc::vec![
                Cbor::UInt(0x8000_0054),
                Cbor::UInt(0x8000_0000),
                Cbor::UInt(1)
            ])
        );
        assert_eq!(
            value("b64:AQID").unwrap(),
            Cbor::Bytes(alloc::vec![1, 2, 3])
        );
        assert_eq!(value("mainnet").unwrap(), Cbor::Text("mainnet".into()));
        assert_eq!(base64(&[1, 2, 3, 4]), "AQIDBA==");
        assert_eq!(unbase64("AQIDBA==").unwrap(), [1, 2, 3, 4]);
        let reply = Cbor::Map(alloc::vec![
            (Cbor::Text("id".into()), Cbor::Text("1".into())),
            (Cbor::Text("result".into()), Cbor::Bool(true)),
        ]);
        assert_eq!(check(&reply, true, &["=true".into()]).unwrap(), "true");
        assert!(check(&reply, false, &[]).is_err());
    }
}
