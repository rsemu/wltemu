//! The LNbits hardware wallet's (Bowser's) serial protocol, spoken natively
//! (docs/wallets/lnbits.md, *The host link*).
//!
//! Bowser (`lnbits/hardware-wallet`, MIT; its README's *Device commands* and
//! each command's file, `wallet/7xx_cmd_*.ino`) reads one command per line,
//! `/command arg arg ...`, and answers with lines of the same form. Before a
//! session is paired everything is plain text. `/pair <pubkey>` pairs it: the
//! host's secp256k1 public key (x and y, 128 hex digits), the device's in the
//! answer `/pair 0 <pubkey>`, and the shared secret is the x coordinate of
//! their ECDH product (`legacyCompatibleEcdh`, `wallet/410_bitcoin.ino`).
//! The device shows `Code:` and the first five hex digits of the SHA-256 of
//! that secret's hex, in capitals (`wallet/712_cmd_pair.ino`). From then on
//! every command but `/ping`, `/pair` and `/check-pairing`, and every answer
//! to one, is a line of hex: AES-256-CBC under the secret of
//! `"<length> <message>"` padded with spaces to whole blocks, then the
//! 16-byte IV (`encryptDataWithIv`, `decryptDataWithIv`,
//! `wallet/500_crypto.ino`). The PSBT transfer's acknowledgements and the
//! review progress (`/psbt-begin`, `/psbt-chunk`, `/psbt-review`) stay plain.
//!
//! A scenario's steps:
//!
//! ```text
//! lnbits pair                       pair; $LNBITS is the code the device shows
//! lnbits send /COMMAND [ARG ...]    one command line
//! lnbits expect /COMMAND [WORD ...] [within <time>]
//!                                   the next line answering /COMMAND, each
//!                                   WORD the answer's word there (`*` any);
//!                                   $LNBITS the words after those
//! lnbits psbt NETWORK BASE64        a PSBT in 64-character chunks
//!                                   (/psbt-begin, /psbt-chunk, /psbt-commit),
//!                                   each acknowledgement awaited
//! ```
//!
//! The host's key and IVs are minted deterministically (from a fixed label
//! and a counter), so a run replays bit for bit; the device's come from its
//! own RNG, which the machine seed drives.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{DriveError, Driver};

/// An `lnbits` step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `lnbits pair`.
    Pair,
    /// `lnbits send /COMMAND [ARG ...]`: the line.
    Send(String),
    /// `lnbits expect /COMMAND [WORD ...] [within <time>]`.
    Expect(String, Vec<String>, u64),
    /// `lnbits psbt NETWORK BASE64`.
    Psbt(String, String),
}

/// The default limit of `lnbits expect`: 60 s.
const LIMIT: u64 = 60_000_000_000;

/// Parse an `lnbits ...` line's words (`w[0]` is `lnbits`).
pub fn parse(w: &[String], dur: &dyn Fn(&str) -> Result<u64, String>) -> Result<Step, String> {
    let usage = "lnbits wants `pair`, `send /COMMAND [ARG ...]`, `expect /COMMAND [WORD ...] [within <time>]` or `psbt NETWORK BASE64`";
    match w.get(1).map(String::as_str) {
        Some("pair") if w.len() == 2 => Ok(Step::Pair),
        Some("send") if w.get(2).is_some_and(|c| c.starts_with('/')) => {
            Ok(Step::Send(w[2..].join(" ")))
        }
        Some("expect") if w.get(2).is_some_and(|c| c.starts_with('/')) => {
            let mut rest = &w[3..];
            let mut limit = LIMIT;
            if let [head @ .., kw, t] = rest
                && kw == "within"
            {
                limit = dur(t)?;
                rest = head;
            }
            Ok(Step::Expect(w[2].clone(), rest.to_vec(), limit))
        }
        Some("psbt") if w.len() == 4 => Ok(Step::Psbt(w[2].clone(), w[3].clone())),
        _ => Err(usage.into()),
    }
}

/// Commands Bowser takes in plain text even in a paired session
/// (`isEncryptedCommand`, `wallet/700_commands.ino`).
fn plain(command: &str) -> bool {
    matches!(command, "/pair" | "/check-pairing" | "/ping")
}

/// The PSBT chunk length (`BOWSER_PSBT_SERIAL_CHUNK_LENGTH`).
const CHUNK: usize = 64;

/// The host side of the link: the session key once paired, the lines that
/// have come back that no step took yet.
#[derive(Debug, Default)]
pub struct Host {
    /// The AES-256 key: the ECDH secret.
    key: Option<[u8; 32]>,
    /// IVs sent so far (the next IV's counter).
    ivs: u64,
    /// Bytes not yet a whole line.
    rx: Vec<u8>,
}

#[cfg(feature = "lnbits")]
mod crypto {
    use purecrypto::cipher::{Aes256, Cbc};
    use purecrypto::ec::secp256k1::{AffinePoint, ProjectivePoint, Scalar};
    use purecrypto::hash::sha256;

    use alloc::string::String;
    use alloc::vec::Vec;

    /// The host's key pair: a scalar from a fixed label (re-hashed until it
    /// is one), and its public point as x and y.
    pub fn host_key() -> ([u8; 32], [u8; 64]) {
        let mut k = sha256(b"wltemu lnbits host key");
        while Scalar::from_bytes_be(&k).is_err() || k == [0; 32] {
            k = sha256(&k);
        }
        let s = Scalar::from_bytes_be(&k).expect("re-hashed into range");
        let p = ProjectivePoint::mul_generator(&s)
            .to_affine()
            .expect("a non-zero scalar");
        let mut xy = [0u8; 64];
        xy[..32].copy_from_slice(&p.x_bytes());
        xy[32..].copy_from_slice(&p.y_bytes());
        (k, xy)
    }

    /// The x coordinate of `secret` times the point `xy`.
    pub fn ecdh(secret: &[u8; 32], xy: &[u8; 64]) -> Option<[u8; 32]> {
        let mut sec1 = [4u8; 65];
        sec1[1..].copy_from_slice(xy);
        let q = AffinePoint::from_sec1(&sec1).ok()?;
        let s = Scalar::from_bytes_be(secret).ok()?;
        let p = q.to_projective().mul(&s).to_affine()?;
        Some(p.x_bytes())
    }

    /// `msg` as Bowser's `encryptDataWithIv` sends it: hex.
    pub fn encrypt(key: &[u8; 32], iv: &[u8; 16], msg: &str) -> String {
        let mut data = alloc::format!("{} {msg}", msg.len()).into_bytes();
        data.resize(data.len().next_multiple_of(16), b' ');
        Cbc::new(Aes256::new(key), iv)
            .encrypt(&mut data)
            .expect("whole blocks");
        let mut out = super::super::proto::hex(&data);
        out.push_str(&super::super::proto::hex(iv));
        out
    }

    /// A hex line back to its message, as `decryptDataWithIv` reads it.
    pub fn decrypt(key: &[u8; 32], line: &str) -> Option<String> {
        if line.len() < 64 || !(line.len() - 32).is_multiple_of(32) {
            return None;
        }
        let raw = super::super::proto::unhex(line)?;
        let (ct, iv) = raw.split_at(raw.len() - 16);
        let mut pt: Vec<u8> = ct.to_vec();
        Cbc::new(Aes256::new(key), iv.try_into().ok()?)
            .decrypt(&mut pt)
            .ok()?;
        let text = String::from_utf8_lossy(&pt).into_owned();
        let (len, rest) = text.split_once(' ')?;
        let len: usize = len.parse().ok()?;
        rest.get(..len).map(String::from)
    }

    /// The SHA-256 of `data`, as hex.
    pub fn sha256_hex(data: &[u8]) -> String {
        super::super::proto::hex(&sha256(data))
    }

    /// An IV from a counter.
    pub fn iv(n: u64) -> [u8; 16] {
        let mut m = b"wltemu lnbits iv ".to_vec();
        m.extend_from_slice(&n.to_le_bytes());
        let h = sha256(&m);
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&h[..16]);
        iv
    }
}

impl Host {
    /// Send `line` (a command and its arguments), encrypted if the session
    /// is paired and the command is one Bowser decrypts. Returns what went
    /// out, for the log.
    pub fn send(&mut self, d: &mut Driver, line: &str) -> Result<String, DriveError> {
        let command = line.split(' ').next().unwrap_or("");
        let wire = match self.key {
            Some(key) if !plain(command) => {
                self.ivs += 1;
                self.seal(&key, line)
            }
            _ => line.to_string(),
        };
        let mut bytes = wire.clone().into_bytes();
        bytes.push(b'\n');
        d.wallet_mut().usb_send(&bytes);
        Ok(wire)
    }

    /// The next line from the device, decrypted when it is a session line,
    /// waiting at most `limit` ns.
    pub fn line(&mut self, d: &mut Driver, limit: u64) -> Result<String, DriveError> {
        let start = d.now_ns();
        loop {
            self.rx.extend_from_slice(&d.wallet_mut().usb_take());
            while let Some(n) = self.rx.iter().position(|&b| b == b'\n') {
                let raw: Vec<u8> = self.rx.drain(..=n).collect();
                let text = String::from_utf8_lossy(&raw).trim().to_string();
                if text.is_empty() {
                    continue;
                }
                return Ok(self.open(text));
            }
            if d.now_ns() - start >= limit {
                return Err(DriveError::Timeout {
                    what: "a line from Bowser".into(),
                    waited_ns: d.now_ns() - start,
                    seen: d.describe(),
                });
            }
            d.run(d.poll_ns)?;
        }
    }

    /// `line` encrypted under `key` with the next IV.
    #[cfg(feature = "lnbits")]
    fn seal(&self, key: &[u8; 32], line: &str) -> String {
        crypto::encrypt(key, &crypto::iv(self.ivs), line)
    }

    /// Without the crypto, no session can have been paired.
    #[cfg(not(feature = "lnbits"))]
    fn seal(&self, _key: &[u8; 32], line: &str) -> String {
        line.to_string()
    }

    /// A line as the device meant it: decrypted when it is one.
    fn open(&self, text: String) -> String {
        #[cfg(feature = "lnbits")]
        if let Some(key) = &self.key
            && !text.starts_with('/')
            && let Some(m) = crypto::decrypt(key, &text)
        {
            return m;
        }
        text
    }

    /// The next line answering `command`, the others it passes logged in
    /// `skipped`. Returns the words after the command and the ones `want`
    /// checked.
    pub fn expect(
        &mut self,
        d: &mut Driver,
        command: &str,
        want: &[String],
        limit: u64,
        skipped: &mut Vec<String>,
    ) -> Result<String, DriveError> {
        let start = d.now_ns();
        loop {
            let left = limit.saturating_sub(d.now_ns() - start);
            let line = self.line(d, left).map_err(|e| match e {
                DriveError::Timeout {
                    waited_ns, seen, ..
                } => DriveError::Timeout {
                    what: format!("{command} from Bowser"),
                    waited_ns,
                    seen: format!("{seen}; lines: {}", skipped.join(" | ")),
                },
                e => e,
            })?;
            let mut words = line.split(' ');
            if words.next() != Some(command) {
                skipped.push(line);
                continue;
            }
            let got: Vec<&str> = words.collect();
            for (i, w) in want.iter().enumerate() {
                if w != "*" && got.get(i) != Some(&w.as_str()) {
                    return Err(DriveError::Failed {
                        what: format!("lnbits expect {command} {}", want.join(" ")),
                        seen: line,
                    });
                }
            }
            return Ok(got.get(want.len()..).unwrap_or(&[]).join(" "));
        }
    }

    /// Pair: `/pair <host key>`, the device's key back, the shared secret.
    /// Returns the code the device shows for it.
    #[cfg(feature = "lnbits")]
    pub fn pair(
        &mut self,
        d: &mut Driver,
        skipped: &mut Vec<String>,
    ) -> Result<String, DriveError> {
        let (secret, public) = crypto::host_key();
        self.key = None;
        self.send(d, &format!("/pair {}", super::proto::hex(&public)))?;
        let got = self.expect(d, "/pair", &["0".into()], 20_000_000_000, skipped)?;
        let theirs = got.as_str();
        let bad = || DriveError::Failed {
            what: "Bowser's public key (128 hex digits) in its /pair answer".into(),
            seen: got.clone(),
        };
        let xy: [u8; 64] = super::proto::unhex(theirs)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(bad)?;
        let shared = crypto::ecdh(&secret, &xy).ok_or_else(bad)?;
        self.key = Some(shared);
        let code = crypto::sha256_hex(super::proto::hex(&shared).as_bytes());
        Ok(code[..5].to_ascii_uppercase())
    }

    /// Pair, without the crypto this build lacks.
    #[cfg(not(feature = "lnbits"))]
    pub fn pair(&mut self, _d: &mut Driver, _s: &mut Vec<String>) -> Result<String, DriveError> {
        Err(DriveError::Failed {
            what: "lnbits pair: built without the `lnbits` feature".into(),
            seen: String::new(),
        })
    }

    /// Send a PSBT as `/psbt-begin`, 64-character `/psbt-chunk`s and
    /// `/psbt-commit`, each acknowledgement awaited (`wallet/718_cmd_sign_psbt.ino`).
    pub fn psbt(
        &mut self,
        d: &mut Driver,
        network: &str,
        base64: &str,
        skipped: &mut Vec<String>,
    ) -> Result<usize, DriveError> {
        self.send(d, &format!("/psbt-begin {network} {}", base64.len()))?;
        let chunks = base64.len().div_ceil(CHUNK);
        self.expect(
            d,
            "/psbt-begin",
            &["1".into(), chunks.to_string()],
            LIMIT,
            skipped,
        )?;
        for (i, c) in base64.as_bytes().chunks(CHUNK).enumerate() {
            let c = core::str::from_utf8(c).unwrap_or("");
            self.send(d, &format!("/psbt-chunk {i} {c}"))?;
            self.expect(
                d,
                "/psbt-chunk",
                &["1".into(), i.to_string()],
                LIMIT,
                skipped,
            )?;
        }
        self.send(d, "/psbt-commit")?;
        Ok(chunks)
    }
}

#[cfg(feature = "lnbits")]
pub mod live;

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn steps_parse() {
        let dur = |_: &str| Ok(5_000_000_000);
        assert_eq!(parse(&words("lnbits pair"), &dur).unwrap(), Step::Pair);
        assert_eq!(
            parse(&words("lnbits send /restore pw abandon about"), &dur).unwrap(),
            Step::Send("/restore pw abandon about".into())
        );
        assert_eq!(
            parse(&words("lnbits expect /xpub 1 * within 5s"), &dur).unwrap(),
            Step::Expect("/xpub".into(), words("1 *"), 5_000_000_000)
        );
        assert!(parse(&words("lnbits send restore"), &dur).is_err());
        assert!(plain("/ping") && !plain("/seed"));
    }

    #[cfg(feature = "lnbits")]
    #[test]
    fn the_session_cipher_round_trips() {
        let key = [7u8; 32];
        let line = crypto::encrypt(&key, &crypto::iv(1), "/seed 1");
        // "7 /seed 1" is nine bytes: one block, then the IV.
        assert_eq!(line.len(), 32 + 32);
        assert_eq!(crypto::decrypt(&key, &line).as_deref(), Some("/seed 1"));
        // Both ends of an ECDH agree.
        let (a, pa) = crypto::host_key();
        let mut b = [0u8; 32];
        b[31] = 5;
        let pb = {
            use purecrypto::ec::secp256k1::{ProjectivePoint, Scalar};
            let p = ProjectivePoint::mul_generator(&Scalar::from_bytes_be(&b).unwrap())
                .to_affine()
                .unwrap();
            let mut xy = [0u8; 64];
            xy[..32].copy_from_slice(&p.x_bytes());
            xy[32..].copy_from_slice(&p.y_bytes());
            xy
        };
        assert_eq!(crypto::ecdh(&a, &pb), crypto::ecdh(&b, &pa));
    }
}
