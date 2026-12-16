//! The web UI's card panel: the microSD card in a wallet's slot, from the
//! page, over the local server and in the browser alike
//! ([`super::panel`]). What a scenario's `card` steps and `wltemu run
//! --card` do: put a file on a card (a blank one if the slot is empty),
//! take the file the device wrote off it, insert or eject a whole image.
//!
//! The files are the card's root directory, through [`crate::fatlite`] on
//! both backends (fstool, behind the CLI's `crate::fat`, does not link on
//! wasm32), so a card made from the page is the same bytes in the tab and
//! over the server. Every change goes in as the device sees a person do it
//! ([`crate::wallet::Wallet::insert_card`]): to put a file on, the card is
//! ejected, written and pushed in again.
//!
//! Calls ([`call`]); `slot` is 0 when absent:
//!
//! - `status`: `{"slots":n,"cards":[{"inserted":b,"bytes":n,"files":[{name,
//!   len,dir}]|null,"error":s|null}, ...]}`, one per slot (`error`: the card
//!   holds no FAT volume this can read).
//! - `blank {slot}`: a blank 32 MiB card ([`crate::fatlite::format`]), in.
//! - `insert {slot}`: the bytes given, as a card image, in.
//! - `eject {slot}`.
//! - `put {slot, name}`: the bytes given as file `name` in the root; a
//!   blank card first if the slot is empty.
//! - `remove {slot, name}`.
//! - `get {slot, name}`: the file's bytes (a `*` or `?` in `name` is a
//!   glob that must match one file).
//! - `image {slot}`: the whole card's bytes.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Driver;
use crate::fatlite as fat;
use crate::json::{self, Value as Json};

/// The size of a blank card: what the Coldcard boards' socket holds
/// (`machines/coldcard-*.board`).
pub const BLANK: usize = 32 << 20;

/// What a call answers: JSON, or bytes (a file, an image).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// JSON text.
    Json(String),
    /// Raw bytes, and JSON about them (`{"name":...,"bytes":n}`).
    Bytes(Vec<u8>, String),
}

fn slot(d: &Driver, args: &Json) -> Result<usize, String> {
    let n = d.wallet().card_slots();
    if n == 0 {
        return Err(String::from("this board has no card slot"));
    }
    let s = args.get("slot").num().unwrap_or(0.0);
    if s < 0.0 || s as usize >= n || (s as i64) as f64 != s {
        return Err(format!("slot: 0 to {}", n - 1));
    }
    Ok(s as usize)
}

fn status(d: &Driver) -> String {
    let w = d.wallet();
    let mut o = format!("{{\"slots\":{},\"cards\":[", w.card_slots());
    for i in 0..w.card_slots() {
        if i > 0 {
            o.push(',');
        }
        match w.card(i) {
            None => o.push_str("{\"inserted\":false,\"bytes\":0,\"files\":null,\"error\":null}"),
            Some(img) => {
                o.push_str(&format!("{{\"inserted\":true,\"bytes\":{},", img.len()));
                match fat::list(&img) {
                    Ok(files) => {
                        o.push_str("\"files\":[");
                        for (k, f) in files.iter().enumerate() {
                            if k > 0 {
                                o.push(',');
                            }
                            o.push_str("{\"name\":");
                            json::string(&mut o, &f.name);
                            o.push_str(&format!(",\"len\":{},\"dir\":{}}}", f.len, f.dir));
                        }
                        o.push_str("],\"error\":null}");
                    }
                    Err(e) => {
                        o.push_str("\"files\":null,\"error\":");
                        json::string(&mut o, &e.0);
                        o.push('}');
                    }
                }
            }
        }
    }
    o.push_str("]}");
    o
}

fn name_arg(args: &Json) -> Result<&str, String> {
    args.get("name")
        .str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or_else(|| String::from("name: the file's name"))
}

/// The file `pattern` names on `img`: itself, or the one file a glob
/// matches.
fn resolve(img: &[u8], pattern: &str) -> Result<String, String> {
    let p = pattern.trim_start_matches('/');
    if !p.contains(['*', '?']) {
        return Ok(p.into());
    }
    let hits: Vec<String> = fat::list(img)
        .map_err(|e| e.0)?
        .into_iter()
        .filter(|e| !e.dir && fat::matches(p, &e.name))
        .map(|e| e.name)
        .collect();
    match hits.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!("no file matches {pattern:?}")),
        many => Err(format!("{pattern:?} matches {}", many.join(", "))),
    }
}

/// Answer one front-end call on the interactive wallet's driver (`None`
/// while no wallet runs): the module's calls. `data` is the bytes a call
/// takes (`insert`, `put`).
pub fn call(
    d: Option<&mut Driver>,
    call: &str,
    args: &Json,
    data: Option<&[u8]>,
) -> Result<Reply, String> {
    let d = d.ok_or("no wallet is running")?;
    if call == "status" {
        return Ok(Reply::Json(status(d)));
    }
    let s = slot(d, args)?;
    let e = |e: crate::Error| format!("{e}");
    let data = || data.ok_or_else(|| format!("{call}: no bytes were sent"));
    let w = d.wallet_mut();
    match call {
        "blank" => {
            let img = fat::format(BLANK, "").map_err(|e| e.0)?;
            w.insert_card(s, &img).map_err(e)?;
        }
        "insert" => w.insert_card(s, data()?).map_err(e)?,
        "eject" => {
            if w.card(s).is_some() {
                w.eject_card(s).map_err(e)?;
            }
        }
        "put" | "remove" => {
            let name = name_arg(args)?;
            let mut img = match w.card(s) {
                Some(img) => img,
                None if call == "put" => fat::format(BLANK, "").map_err(|e| e.0)?,
                None => return Err(String::from("the slot is empty")),
            };
            if call == "put" {
                fat::write(&mut img, name, data()?).map_err(|e| e.0)?;
            } else {
                fat::remove(&mut img, name).map_err(|e| e.0)?;
            }
            // Out, written, back in: as a person would.
            if w.card(s).is_some() {
                w.eject_card(s).map_err(e)?;
            }
            w.insert_card(s, &img).map_err(e)?;
        }
        "get" => {
            let img = w.card(s).ok_or("the slot is empty")?;
            let name = resolve(&img, name_arg(args)?)?;
            let bytes = fat::read(&img, &name).map_err(|e| e.0)?;
            let mut j = String::from("{\"name\":");
            json::string(&mut j, &name);
            j.push_str(&format!(",\"bytes\":{}}}", bytes.len()));
            return Ok(Reply::Bytes(bytes, j));
        }
        "image" => {
            let img = w.card(s).ok_or("the slot is empty")?;
            let j = format!("{{\"name\":\"card{s}.img\",\"bytes\":{}}}", img.len());
            return Ok(Reply::Bytes(img, j));
        }
        _ => return Err(format!("unknown card call {call:?}")),
    }
    Ok(Reply::Json(status(d)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_want_one_file() {
        let mut img = fat::format(BLANK, "").unwrap();
        fat::write(&mut img, "unsigned.psbt", b"a").unwrap();
        fat::write(&mut img, "unsigned-signed.psbt", b"b").unwrap();
        assert_eq!(
            resolve(&img, "*-signed.psbt").unwrap(),
            "unsigned-signed.psbt"
        );
        assert!(resolve(&img, "*.psbt").is_err());
        assert_eq!(resolve(&img, "/x.psbt").unwrap(), "x.psbt");
    }

    #[test]
    fn without_a_wallet() {
        let j = crate::json::parse(b"{}").unwrap();
        assert!(call(None, "status", &j, None).is_err());
    }
}
