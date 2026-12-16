//! What the web UI's host panels share: the Jade, LNbits and Coldcard
//! (ckcc) hosts ([`super::jade::live`], [`super::lnbits::live`],
//! `super::ckcc::live`) and the microSD card ([`super::card`]).
//!
//! Each panel is one JSON-in, JSON-out `call` on the [`Driver`] that runs the
//! interactive wallet, as the Trezor host panel is
//! ([`super::trezor::live`]), so `wltemu serve` and the browser build are two
//! transports over the same code. A USB host session is a driver
//! [`super::Attachment`] pumped every millisecond of virtual time: a request
//! goes out when the page asks, the device's answers are read as they come,
//! while the page keeps pressing the device's keys. Every message both ways
//! is kept as a [`Logged`], the Trezor session's record, and goes out as the
//! Trezor panel's history entries ([`super::trezor::live::logged_json`]).
//!
//! Requests and answers: `{"call": ..., "args": {...}}` in, `{"ok": ...}` or
//! `{"error": "..."}` out ([`call_text`]); a session's history is
//! `{"session":true, <the protocol's state>, "next":n, "entries":[...]}`
//! ([`history_json`]). docs/automation.md, "The host panels".

use alloc::format;
use alloc::string::{String, ToString};

use super::Driver;
use super::trezor::Logged;
use crate::json::{self, Value as Json};

/// `{"session":true,<state>"next":n,"entries":[...]}`: the history from
/// entry `from` on. `state` is the protocol's own members, each followed by
/// a comma (`"paired":true,`), or empty.
pub fn history_json(state: &str, history: &[Logged], from: usize) -> String {
    let mut o = format!(
        "{{\"session\":true,{state}\"next\":{},\"entries\":[",
        history.len()
    );
    for (i, l) in history.iter().enumerate().skip(from) {
        if i > from {
            o.push(',');
        }
        super::trezor::live::logged_json(&mut o, i, l);
    }
    o.push_str("]}");
    o
}

/// The `history {from}` answer of a panel with no session.
pub const NO_SESSION: &str = "{\"session\":false}";

/// `call` with the request as JSON text, `{"call": ..., "args": {...}}`,
/// and the answer as `{"ok": ...}` or `{"error": "..."}`: what a browser
/// export hands back.
pub fn call_text(
    d: Option<&mut Driver>,
    request: &[u8],
    call: impl FnOnce(Option<&mut Driver>, &str, &Json) -> Result<String, String>,
) -> String {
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

/// The `from` argument of a `history` call.
pub fn from_arg(args: &Json) -> usize {
    args.get("from").num().unwrap_or(0.0).max(0.0) as usize
}

/// Whether some host session already holds the wallet's USB: a Trezor
/// session, or one of these panels'. One at a time: each reads everything
/// the device sends.
pub fn usb_holder(d: &Driver) -> Option<&'static str> {
    if d.attachment::<super::trezor::Session>().is_some() {
        return Some("a Trezor host session");
    }
    if d.attachment::<super::jade::live::Session>().is_some() {
        return Some("a Jade host session");
    }
    #[cfg(feature = "lnbits")]
    if d.attachment::<super::lnbits::live::Session>().is_some() {
        return Some("an LNbits host session");
    }
    #[cfg(feature = "btc")]
    if d.attachment::<super::bitbox::Session>().is_some() {
        return Some("a BitBox02 host session");
    }
    #[cfg(feature = "btc")]
    if d.attachment::<super::ckcc::Session>().is_some() {
        return Some("a ckcc host session");
    }
    None
}

/// Stop every host session of these panels (a loaded state: their half of
/// the conversation belongs to the run being replaced).
pub fn detach_all(d: &mut Driver) {
    d.detach::<super::jade::live::Session>();
    #[cfg(feature = "lnbits")]
    d.detach::<super::lnbits::live::Session>();
    #[cfg(feature = "btc")]
    d.detach::<super::ckcc::Session>();
}

/// Bytes from a JSON string: `hex:...`, `b64:...`, or else its UTF-8.
pub fn bytes_arg(v: &Json, what: &str) -> Result<alloc::vec::Vec<u8>, String> {
    let s = v.str().ok_or_else(|| format!("{what}: a string"))?;
    if let Some(h) = s.strip_prefix("hex:") {
        let h: String = h.chars().filter(|c| !c.is_whitespace()).collect();
        return super::proto::unhex(&h).ok_or_else(|| format!("{what}: not hex"));
    }
    if let Some(b) = s.strip_prefix("b64:") {
        return unbase64(b).ok_or_else(|| format!("{what}: not Base64"));
    }
    Ok(s.as_bytes().to_vec())
}

/// RFC 4648 Base64 (whitespace skipped, padding optional).
pub fn unbase64(s: &str) -> Option<alloc::vec::Vec<u8>> {
    let mut out = alloc::vec::Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// RFC 4648 Base64, padded.
pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for n in 0..10 {
            let d: alloc::vec::Vec<u8> = (0..n).map(|i| (i * 37 + 5) as u8).collect();
            assert_eq!(unbase64(&base64(&d)).unwrap(), d);
        }
        assert_eq!(base64(b"hi!"), "aGkh");
        assert_eq!(base64(b"h"), "aA==");
    }
}
