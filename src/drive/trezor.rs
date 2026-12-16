//! The host side of the Trezor wire protocol, spoken natively: what a host
//! tool does over USB, done by the scenario itself, so a run needs nothing
//! installed beside wltemu and the browser can do the same.
//!
//! Framing, as observed on the emulated interrupt endpoint and on trezorlib's
//! UDP transport (docs/automation.md, `udp:`; no Trezor source read): a
//! message is `##`, its type (u16, big-endian), its length (u32,
//! big-endian) and its protobuf payload, cut into 64-byte reports that each
//! start with `?` (63 bytes of message per report, the last zero-padded).
//!
//! The schema ([`schema`]) was learned from a published firmware image
//! (docs/wallets/trezor.md, *Wire protocol*), never from Trezor's source.
//!
//! A [`Session`] is a driver [`Attachment`]: pumped every millisecond of
//! virtual time, it sends what the scenario queued, reassembles what the
//! device answers, and does what any host does without being asked:
//! `ButtonAck` for a `ButtonRequest` (the device then waits for its own
//! button, which the scenario presses), the passphrase for a
//! `PassphraseRequest` when one is set. Every message both ways is kept
//! in [`Session::history`], for a log or a web page.

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::Attachment;
use super::proto::{self, Fields, Schema, Value};
use crate::wallet::Wallet;

pub mod live;
pub mod matrix;
pub mod schema;
#[cfg(feature = "btc")]
pub mod sign;
#[cfg(feature = "trezor")]
pub mod thp;
pub mod update;

/// The bytes of one message on the wire: 64-byte reports.
pub fn frame(wire_id: u16, payload: &[u8]) -> Vec<u8> {
    let mut msg = b"##".to_vec();
    msg.extend_from_slice(&wire_id.to_be_bytes());
    msg.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    msg.extend_from_slice(payload);
    let mut out = Vec::with_capacity(msg.len().div_ceil(63) * 64);
    for chunk in msg.chunks(63) {
        out.push(b'?');
        out.extend_from_slice(chunk);
        out.resize(out.len().next_multiple_of(64), 0);
    }
    out
}

/// Reassembles messages from reports.
#[derive(Debug, Default)]
pub struct Reassembly {
    buf: Vec<u8>,
    /// Type and length of the message being collected.
    head: Option<(u16, usize)>,
    pending: Vec<u8>,
}

impl Reassembly {
    /// Feed bytes as the device sent them; every message completed.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<(u16, Vec<u8>)> {
        self.pending.extend_from_slice(bytes);
        let mut done = Vec::new();
        while self.pending.len() >= 64 {
            let report: Vec<u8> = self.pending.drain(..64).collect();
            if report[0] != b'?' {
                continue;
            }
            match self.head {
                None if report.starts_with(b"?##") => {
                    let id = u16::from_be_bytes([report[3], report[4]]);
                    let len = u32::from_be_bytes([report[5], report[6], report[7], report[8]]);
                    self.head = Some((id, len as usize));
                    self.buf.clear();
                    self.buf.extend_from_slice(&report[9..]);
                }
                None => continue,
                Some(_) => self.buf.extend_from_slice(&report[1..]),
            }
            if let Some((id, len)) = self.head
                && self.buf.len() >= len
            {
                self.buf.truncate(len);
                done.push((id, core::mem::take(&mut self.buf)));
                self.head = None;
            }
        }
        done
    }

    /// Nothing half-received: no partial report or message held.
    pub fn is_idle(&self) -> bool {
        self.head.is_none() && self.pending.is_empty()
    }
}

/// Which way a message went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Host to device.
    Out,
    /// Device to host.
    In,
}

/// One message, as kept in [`Session::history`].
#[derive(Clone, Debug)]
pub struct Logged {
    /// Which way.
    pub dir: Dir,
    /// Virtual time it was queued or completed, in nanoseconds since the
    /// session started.
    pub at_ns: u64,
    /// The message type's name (`#<id>` when the schema lacks it).
    pub name: String,
    /// Its wire type.
    pub wire_id: u16,
    /// Its fields.
    pub fields: Fields,
    /// Whether the session answered it by itself.
    pub auto: bool,
}

impl Logged {
    /// `-> Name {fields}` / `<- Name {fields}`, for logs.
    pub fn line(&self) -> String {
        let arrow = if self.dir == Dir::Out { "->" } else { "<-" };
        let auto = if self.auto { " (auto)" } else { "" };
        format!(
            "trezor {arrow} {} {}{auto}",
            self.name,
            Value::Msg(self.fields.clone()).text()
        )
    }
}

/// A host session with the device.
#[derive(Debug)]
pub struct Session {
    schema: &'static Schema,
    /// Queued messages: THP session id (0 off THP), wire type, payload.
    out: VecDeque<(u8, u16, Vec<u8>)>,
    rx: Reassembly,
    /// Messages from the device the scenario has not consumed, oldest first.
    pub inbox: VecDeque<Logged>,
    /// Every message both ways.
    pub history: Vec<Logged>,
    /// Lines not yet given to the scenario's log.
    pub log: Vec<String>,
    /// Answer `ButtonRequest` with `ButtonAck` (on by default).
    pub auto_button_ack: bool,
    /// Answer `PassphraseRequest` with this passphrase, when set.
    pub passphrase: Option<String>,
    /// Answer `EntropyRequest` (a KeepKey's or a Model One's `ResetDevice`)
    /// with `EntropyAck` of these bytes, when set: the host's share of the
    /// new seed, fixed by the front end so a run stays a function of its
    /// inputs.
    pub entropy: Option<Vec<u8>>,
    /// Answer `TxRequest` from this transaction, when set (`SignTx`).
    #[cfg(feature = "btc")]
    pub sign: Option<sign::SignPlan>,
    /// Answer `FirmwareRequest` from this image, when set ([`Session::start_upload`]).
    pub upload: Option<update::Upload>,
    now_ns: u64,
    /// History entries [`Session::take_new`] has not returned yet.
    reported: usize,
    /// The Trezor Host Protocol link, when the session speaks THP
    /// ([`Session::start_thp`]); the old `?##` framing otherwise.
    #[cfg(feature = "trezor")]
    pub thp: Option<thp::Link>,
    /// The THP session messages go on (0, seedless, until
    /// `ThpCreateNewSession` opens one).
    pub thp_sid: u8,
    #[cfg(feature = "trezor")]
    thp_next_sid: u8,
    /// Code-entry pairing: the device's commitment, the host's challenge
    /// and the device's CPace key, as they come.
    #[cfg(feature = "trezor")]
    thp_pairing: ThpPairing,
    /// The pairing credential the device gave (`ThpCredentialResponse`)
    /// and its static key: presented again at the next connection.
    #[cfg(feature = "trezor")]
    thp_credential: Option<ThpCredential>,
    /// Retransmissions a `trezor drop` step caused and the inbox is still
    /// owed (each arrives as `ThpRetransmission`).
    #[cfg(feature = "trezor")]
    thp_resends_owed: u32,
}

/// A pairing credential, as `ThpCredentialResponse` gives it.
#[cfg(feature = "trezor")]
#[derive(Clone, Debug, PartialEq, Eq)]
struct ThpCredential {
    credential: Vec<u8>,
    trezor_static: [u8; 32],
}

/// What a code-entry pairing has exchanged so far.
#[cfg(feature = "trezor")]
#[derive(Clone, Debug, Default)]
struct ThpPairing {
    commitment: Option<Vec<u8>>,
    challenge: Option<Vec<u8>>,
    trezor_cpace: Option<[u8; 32]>,
    code: Option<String>,
}

impl Session {
    /// A session speaking `schema` ([`schema::SCHEMA`] for Trezor).
    pub fn new(schema: &'static Schema) -> Session {
        Session {
            schema,
            out: VecDeque::new(),
            rx: Reassembly::default(),
            inbox: VecDeque::new(),
            history: Vec::new(),
            log: Vec::new(),
            auto_button_ack: true,
            passphrase: None,
            entropy: None,
            #[cfg(feature = "btc")]
            sign: None,
            upload: None,
            now_ns: 0,
            reported: 0,
            #[cfg(feature = "trezor")]
            thp: None,
            thp_sid: 0,
            #[cfg(feature = "trezor")]
            thp_next_sid: 0,
            #[cfg(feature = "trezor")]
            thp_pairing: ThpPairing::default(),
            #[cfg(feature = "trezor")]
            thp_credential: None,
            #[cfg(feature = "trezor")]
            thp_resends_owed: 0,
        }
    }

    /// Speak THP from now on: allocate a channel and do the handshake (by
    /// itself, at the next pumps); messages queued wait for the channel.
    /// `seed` makes the host's randomness (keys, nonces, challenge).
    ///
    /// On a session that speaks THP already this is a new connection, as a
    /// host application makes when it starts again or the cable was
    /// replugged: a new channel, the same host key, its randomness going
    /// on, and the pairing credential the device gave last presented in the
    /// handshake (the device then answers "paired", and pairing is skipped).
    /// The session id goes back to 0 (seedless).
    ///
    /// `unlock`: the handshake's "try to unlock" bit; a locked device then
    /// asks for its PIN instead of answering "device locked".
    #[cfg(feature = "trezor")]
    pub fn start_thp(&mut self, seed: &[u8], unlock: bool) {
        let mut l = match &self.thp {
            Some(prev) => thp::Link::reconnect(prev),
            None => {
                self.thp_next_sid = 0;
                thp::Link::new(seed)
            }
        };
        l.unlock = unlock;
        l.credential = self.thp_credential.as_ref().map(|c| c.credential.clone());
        l.start();
        self.thp = Some(l);
        self.thp_sid = 0;
        self.thp_pairing = ThpPairing::default();
        self.thp_resends_owed = 0;
    }

    /// Whether the session speaks THP, and whether it holds a pairing
    /// credential for the next connection.
    pub fn thp_status(&self) -> (bool, bool) {
        #[cfg(feature = "trezor")]
        return (self.thp.is_some(), self.thp_credential.is_some());
        #[cfg(not(feature = "trezor"))]
        (false, false)
    }

    /// Lose the next `n` ACKs the host sends (`host`) or the device sends:
    /// the other side then sends its message again, which the inbox gets
    /// as `ThpRetransmission`.
    #[cfg(feature = "trezor")]
    pub fn thp_drop_acks(&mut self, host: bool, n: u32) -> Result<(), String> {
        let link = self.thp.as_mut().ok_or("not speaking THP")?;
        if host {
            link.drop_host_acks += n;
        } else {
            link.ignore_device_acks += n;
        }
        self.thp_resends_owed += n;
        Ok(())
    }

    /// Code-entry pairing: answer the device's CPace key with the code the
    /// user read off its screen (`ThpCodeEntryCpaceHostTag`).
    #[cfg(feature = "trezor")]
    pub fn thp_code(&mut self, code: &str) -> Result<(), String> {
        let link = self.thp.as_mut().ok_or("not speaking THP")?;
        let h = link.handshake_hash().ok_or("no THP handshake yet")?;
        let t = self
            .thp_pairing
            .trezor_cpace
            .ok_or("no ThpCodeEntryCpaceTrezor from the device yet")?;
        // As read off the screen: "267 051".
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let code = code.as_str();
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("{code:?} is not a six-digit code"));
        }
        let private = link.random();
        let (pk, tag) = thp::cpace_host(code.as_bytes(), &h, &private, &t);
        self.thp_pairing.code = Some(code.into());
        self.send(
            "ThpCodeEntryCpaceHostTag",
            alloc::vec![
                (
                    "cpace_host_public_key".to_string(),
                    Value::Bytes(pk.to_vec())
                ),
                ("tag".to_string(), Value::Bytes(tag.to_vec())),
            ],
        )
    }

    /// The schema.
    pub fn schema(&self) -> &'static Schema {
        self.schema
    }

    /// The message called `name`: the schema's, or one of the bootloader's
    /// ([`update::MESSAGES`]).
    pub fn message(&self, name: &str) -> Option<&'static proto::Message> {
        let m = self.schema.message(name).or_else(|| update::message(name));
        #[cfg(feature = "trezor")]
        let m = m.or_else(|| thp::message(name));
        m
    }

    /// Install `image` through the bootloader: send `FirmwareErase` with its
    /// length, then answer each `FirmwareRequest` with the bytes it asks for,
    /// by itself; the bootloader's final `Success` or `Failure` reaches the
    /// inbox ([`update`]).
    pub fn start_upload(&mut self, image: Vec<u8>) -> Result<(), String> {
        let u = update::Upload::new(image);
        let erase = u.erase();
        self.upload = Some(u);
        self.send("FirmwareErase", erase)
    }

    /// Queue message `name` with `fields`; it goes out at the next pump
    /// once the device is configured.
    pub fn send(&mut self, name: &str, fields: Fields) -> Result<(), String> {
        self.send_as(name, fields, false)
    }

    /// Queue a message the schema does not define, by wire id (`#78`), with
    /// its payload as is: for messages older releases use that the schema,
    /// learned from a later image, no longer has.
    pub fn send_raw(&mut self, id: u16, payload: Vec<u8>) {
        let l = Logged {
            dir: Dir::Out,
            at_ns: self.now_ns,
            name: format!("#{id}"),
            wire_id: id,
            fields: alloc::vec![("raw".to_string(), Value::Bytes(payload.clone()))],
            auto: false,
        };
        self.log.push(l.line());
        self.history.push(l);
        self.out.push_back((self.thp_sid, id, payload));
    }

    fn send_as(&mut self, name: &str, fields: Fields, auto: bool) -> Result<(), String> {
        #[cfg(feature = "trezor")]
        let fields = self.thp_outgoing(name, fields);
        let m = self
            .message(name)
            .ok_or_else(|| format!("unknown message {name}"))?;
        let id = m
            .wire_id
            .ok_or_else(|| format!("{name} is not a wire message"))?;
        let payload = proto::encode(self.schema, m, &fields)?;
        let l = Logged {
            dir: Dir::Out,
            at_ns: self.now_ns,
            name: name.to_string(),
            wire_id: id,
            fields,
            auto,
        };
        self.log.push(l.line());
        self.history.push(l);
        self.out.push_back((self.thp_sid, id, payload));
        Ok(())
    }

    /// Take the oldest unconsumed message from the device.
    pub fn take(&mut self) -> Option<Logged> {
        self.inbox.pop_front()
    }

    /// History entries added since the last call (for streaming to a UI).
    pub fn take_new(&mut self) -> &[Logged] {
        let from = self.reported;
        self.reported = self.history.len();
        &self.history[from..]
    }

    /// A `TxRequest` while a [`sign::SignPlan`] is set: answered from it;
    /// `TXFINISHED` goes to the inbox with the signed transaction added as
    /// its `signed_tx` field. Whether it was handled.
    #[cfg(feature = "btc")]
    fn tx_request(&mut self, l: &Logged) -> bool {
        let Some(plan) = self.sign.as_mut() else {
            return false;
        };
        match plan.answer(&l.fields) {
            Ok(Some((name, f))) => {
                if let Err(e) = self.send_as(name, f, true) {
                    self.log
                        .push(format!("trezor: cannot answer TxRequest: {e}"));
                }
            }
            Ok(None) => {
                let mut done = l.clone();
                done.fields.push((
                    "signed_tx".to_string(),
                    Value::Bytes(plan.serialized.clone()),
                ));
                // The history shows it too (a front end's log reads it there).
                if let Some(h) = self.history.last_mut()
                    && h.name == done.name
                {
                    h.fields = done.fields.clone();
                }
                self.inbox.push_back(done);
                // Signed: the next `TxRequest` belongs to another `SignTx`.
                self.sign = None;
            }
            Err(e) => {
                self.log.push(format!("trezor: TxRequest: {e}"));
                self.inbox.push_back(l.clone());
            }
        }
        true
    }

    /// A message from the device during an upload ([`update::Upload::reply`]):
    /// whether the session took it (answered it). The bootloader's verdict
    /// ends the upload and is passed on.
    fn upload_reply(&mut self, l: &Logged) -> bool {
        let Some(u) = self.upload.as_mut() else {
            return false;
        };
        match u.reply(&l.name, &l.fields) {
            Ok(update::Step::Send(fields, shown)) => {
                let m = update::message("FirmwareUpload").expect("defined");
                let id = m.wire_id.expect("a wire message");
                match proto::encode(self.schema, m, &fields) {
                    Ok(payload) => {
                        // Logged with the payload's size, not its bytes.
                        let out = Logged {
                            dir: Dir::Out,
                            at_ns: self.now_ns,
                            name: m.name.to_string(),
                            wire_id: id,
                            fields: shown,
                            auto: true,
                        };
                        self.log.push(out.line());
                        self.history.push(out);
                        self.out.push_back((self.thp_sid, id, payload));
                    }
                    Err(e) => self.log.push(format!("trezor: FirmwareUpload: {e}")),
                }
                true
            }
            Ok(update::Step::Done) => {
                self.log.push(format!(
                    "trezor: firmware upload over: {} of {} bytes in {} piece(s)",
                    u.sent,
                    u.image.len(),
                    u.pieces
                ));
                self.upload = None;
                false
            }
            Ok(update::Step::Pass) => false,
            Err(e) => {
                self.log.push(format!("trezor: {e}"));
                self.upload = None;
                false
            }
        }
    }

    fn received(&mut self, id: u16, payload: &[u8]) {
        let known = self
            .schema
            .by_wire_id(id)
            .or_else(|| update::by_wire_id(id));
        #[cfg(feature = "trezor")]
        let known = known.or_else(|| thp::by_wire_id(id));
        let (name, fields) = match known {
            Some(m) => match proto::decode(self.schema, m, payload) {
                Ok(f) => (m.name.to_string(), f),
                Err(e) => {
                    self.log
                        .push(format!("trezor <- {} undecodable: {e}", m.name));
                    let raw = alloc::vec![("raw".to_string(), Value::Bytes(payload.to_vec()))];
                    (m.name.to_string(), raw)
                }
            },
            None => (
                format!("#{id}"),
                alloc::vec![("raw".to_string(), Value::Bytes(payload.to_vec()))],
            ),
        };
        #[cfg(feature = "trezor")]
        let fields = self.thp_received(&name, fields);
        let auto = match name.as_str() {
            "ButtonRequest" if self.auto_button_ack => Some(("ButtonAck", Vec::new())),
            // Code-entry pairing: the commitment is answered with the
            // host's challenge (32 random bytes).
            #[cfg(feature = "trezor")]
            "ThpCodeEntryCommitment" => self.thp_pairing.challenge.clone().map(|c| {
                (
                    "ThpCodeEntryChallenge",
                    alloc::vec![("challenge".to_string(), Value::Bytes(c))],
                )
            }),
            "EntropyRequest" => self.entropy.clone().map(|e| {
                (
                    "EntropyAck",
                    alloc::vec![("entropy".to_string(), Value::Bytes(e))],
                )
            }),
            "PassphraseRequest" => self.passphrase.clone().map(|p| {
                (
                    "PassphraseAck",
                    alloc::vec![("passphrase".to_string(), Value::Str(p))],
                )
            }),
            _ => None,
        };
        #[cfg(feature = "btc")]
        let signing = name == "TxRequest" && self.sign.is_some();
        #[cfg(not(feature = "btc"))]
        let signing = false;
        // During an upload the bootloader's requests (and the Model One's
        // `Success` to the erase) are the session's.
        let uploading = self
            .upload
            .as_ref()
            .is_some_and(|u| name == "FirmwareRequest" || (name == "Success" && u.pieces == 0));
        let signing = signing || uploading;
        let l = Logged {
            dir: Dir::In,
            at_ns: self.now_ns,
            name,
            wire_id: id,
            fields,
            auto: auto.is_some() || signing,
        };
        self.log.push(l.line());
        self.history.push(l.clone());
        if self.upload.is_some() && self.upload_reply(&l) {
            return;
        }
        #[cfg(feature = "btc")]
        if signing && self.tx_request(&l) {
            return;
        }
        match auto {
            Some((reply, f)) => {
                if let Err(e) = self.send_as(reply, f, true) {
                    self.log
                        .push(format!("trezor: cannot answer {}: {e}", l.name));
                }
            }
            None => self.inbox.push_back(l),
        }
    }

    /// The THP state a run state keeps: the link (channel, keys, nonces,
    /// sequence bits), the session id in use and the pairing's exchange;
    /// empty when the session does not speak THP.
    pub fn thp_save(&self) -> Vec<u8> {
        #[cfg(feature = "trezor")]
        if let Some(b) = self.thp.as_ref().and_then(thp::Link::save) {
            let p = &self.thp_pairing;
            // Version 2 added the credential and the owed retransmissions.
            let mut out = alloc::vec![2, self.thp_sid, self.thp_next_sid];
            for v in [&p.commitment, &p.challenge] {
                let v = v.as_deref().unwrap_or(&[]);
                out.push(v.len() as u8);
                out.extend_from_slice(v);
            }
            out.extend_from_slice(&p.trezor_cpace.unwrap_or([0; 32]));
            let c = p.code.as_deref().unwrap_or("");
            out.push(c.len() as u8);
            out.extend_from_slice(c.as_bytes());
            let cred = self.thp_credential.as_ref();
            let v = cred.map_or(&[][..], |c| &c.credential[..]);
            out.extend_from_slice(&(v.len() as u16).to_le_bytes());
            out.extend_from_slice(v);
            out.extend_from_slice(&cred.map_or([0; 32], |c| c.trezor_static));
            out.extend_from_slice(&self.thp_resends_owed.to_le_bytes());
            out.extend_from_slice(&b);
            return out;
        }
        Vec::new()
    }

    /// Restore what [`Session::thp_save`] kept.
    pub fn thp_load(&mut self, b: &[u8]) -> Result<(), String> {
        if b.is_empty() {
            return Ok(());
        }
        #[cfg(feature = "trezor")]
        {
            let bad = || String::from("a THP state that does not read");
            let mut at = 3usize;
            let (sid, next) = (*b.get(1).ok_or_else(bad)?, *b.get(2).ok_or_else(bad)?);
            let mut field = |n: usize| -> Result<Vec<u8>, String> {
                let v = b.get(at..at + n).ok_or_else(bad)?.to_vec();
                at += n;
                Ok(v)
            };
            let n = usize::from(field(1)?[0]);
            let commitment = field(n)?;
            let n = usize::from(field(1)?[0]);
            let challenge = field(n)?;
            let cp: [u8; 32] = field(32)?.try_into().map_err(|_| bad())?;
            let n = usize::from(field(1)?[0]);
            let code = String::from_utf8(field(n)?).map_err(|_| bad())?;
            let (mut credential, mut owed) = (None, 0);
            if b[0] >= 2 {
                let l = field(2)?;
                let n = usize::from(u16::from_le_bytes([l[0], l[1]]));
                let c = field(n)?;
                let key: [u8; 32] = field(32)?.try_into().map_err(|_| bad())?;
                if !c.is_empty() {
                    credential = Some(ThpCredential {
                        credential: c,
                        trezor_static: key,
                    });
                }
                let o = field(4)?;
                owed = u32::from_le_bytes([o[0], o[1], o[2], o[3]]);
            }
            let link = thp::Link::load(&b[at..]).ok_or_else(bad)?;
            self.thp_credential = credential;
            self.thp_resends_owed = owed;
            self.thp = Some(link);
            self.thp_sid = sid;
            self.thp_next_sid = next;
            self.thp_pairing = ThpPairing {
                commitment: (!commitment.is_empty()).then_some(commitment),
                challenge: (!challenge.is_empty()).then_some(challenge),
                trezor_cpace: (cp != [0; 32]).then_some(cp),
                code: (!code.is_empty()).then_some(code),
            };
            Ok(())
        }
        #[cfg(not(feature = "trezor"))]
        Err("a THP state, and this build has no `trezor` feature".into())
    }

    /// A message about to go on a THP channel: a new session gets a
    /// session id of its own (and the messages after it go with it); a
    /// credential request without the host's key gets it.
    #[cfg(feature = "trezor")]
    fn thp_outgoing(&mut self, name: &str, mut fields: Fields) -> Fields {
        let Some(link) = &self.thp else {
            return fields;
        };
        match name {
            "ThpCreateNewSession" => {
                self.thp_next_sid = self.thp_next_sid.wrapping_add(1).max(1);
                self.thp_sid = self.thp_next_sid;
            }
            "ThpCredentialRequest"
                if !fields.iter().any(|(n, _)| n == "host_static_public_key") =>
            {
                fields.push((
                    "host_static_public_key".to_string(),
                    Value::Bytes(link.static_public().to_vec()),
                ));
            }
            _ => {}
        }
        fields
    }

    /// A THP message from the device, before it is logged: what pairing
    /// keeps of it, and the host's checks added to its fields.
    #[cfg(feature = "trezor")]
    fn thp_received(&mut self, name: &str, mut fields: Fields) -> Fields {
        let Some(link) = self.thp.as_mut() else {
            return fields;
        };
        let bytes = |f: &Fields, n: &str| match proto::get(f, n) {
            Some(Value::Bytes(b)) => Some(b.clone()),
            _ => None,
        };
        match name {
            "ThpCredentialResponse" => {
                let key = bytes(&fields, "trezor_static_public_key")
                    .and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok());
                if let (Some(credential), Some(trezor_static)) = (bytes(&fields, "credential"), key)
                {
                    self.thp_credential = Some(ThpCredential {
                        credential,
                        trezor_static,
                    });
                }
            }
            "ThpCodeEntryCommitment" => {
                self.thp_pairing.commitment = bytes(&fields, "commitment");
                self.thp_pairing.challenge = Some(link.random().to_vec());
            }
            "ThpCodeEntryCpaceTrezor" => {
                self.thp_pairing.trezor_cpace = bytes(&fields, "cpace_trezor_public_key")
                    .and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok());
            }
            "ThpCodeEntrySecret" => {
                // The secret opens the commitment, and with the challenge
                // and the handshake gives the code the user typed.
                let secret = bytes(&fields, "secret").unwrap_or_default();
                let p = &self.thp_pairing;
                let opens = p.commitment.as_deref() == Some(&thp::sha256_of(&secret)[..]);
                let code = match (link.handshake_hash(), &p.challenge) {
                    (Some(h), Some(c)) => Some(thp::code_entry_code(&h, &secret, c)),
                    _ => None,
                };
                let matches =
                    code.is_some_and(|c| p.code.as_deref() == Some(&format!("{c:06}")[..]));
                self.log.push(format!(
                    "trezor: THP code entry: the secret {} the commitment, the code {}",
                    if opens { "opens" } else { "does NOT open" },
                    match code {
                        Some(c) if matches => format!("{c:06} is the one typed"),
                        Some(c) => format!("is {c:06}, NOT the one typed"),
                        None => "cannot be checked".into(),
                    }
                ));
                fields.push(("verified".to_string(), Value::Bool(opens && matches)));
            }
            _ => {}
        }
        fields
    }

    /// One pump of a THP session: packets in, events out, the next message
    /// on its way once the last one is acknowledged.
    #[cfg(feature = "trezor")]
    fn pump_thp(&mut self, wallet: &mut dyn Wallet) {
        let bytes = wallet.usb_take();
        let Some(link) = self.thp.as_mut() else {
            return;
        };
        link.tick(1_000_000);
        let events = link.feed(&bytes);
        for e in events {
            let pseudo = |name: &str, fields: Fields, auto: bool, at_ns: u64| Logged {
                dir: Dir::In,
                at_ns,
                name: name.to_string(),
                wire_id: 0,
                fields,
                auto,
            };
            match e {
                thp::Event::Allocated(cid, props) => {
                    let m = thp::message("ThpDeviceProperties").expect("defined");
                    let mut f = proto::decode(self.schema, m, &props).unwrap_or_default();
                    f.insert(0, ("channel".to_string(), Value::Int(i64::from(cid))));
                    let l = pseudo("ThpChannelAllocation", f, true, self.now_ns);
                    self.log.push(l.line());
                    self.history.push(l);
                }
                thp::Event::Handshake(state) => {
                    // 0 unpaired, 1 paired, 2 paired with autoconnect;
                    // with a credential, whether the device's static key
                    // is the one it was issued with.
                    let mut f = alloc::vec![("state".to_string(), Value::Int(i64::from(state)))];
                    if let (Some(c), Some(link)) = (&self.thp_credential, &self.thp) {
                        let ok = thp::device_static_matches(
                            &c.trezor_static,
                            &link.device_ephemeral,
                            &link.device_masked_static,
                        );
                        f.push(("credential".to_string(), Value::Bool(true)));
                        f.push(("trezor_static".to_string(), Value::Bool(ok)));
                    }
                    let l = pseudo("ThpHandshakeCompletion", f, false, self.now_ns);
                    self.log.push(l.line());
                    self.history.push(l.clone());
                    self.inbox.push_back(l);
                }
                thp::Event::Busy(n) => {
                    let f = alloc::vec![("tries".to_string(), Value::Int(i64::from(n)))];
                    let l = pseudo("ThpTransportBusy", f, true, self.now_ns);
                    self.log.push(l.line());
                    self.history.push(l);
                }
                thp::Event::Resent { by_device } => {
                    let by = if by_device { "device" } else { "host" };
                    let f = alloc::vec![("by".to_string(), Value::Str(by.into()))];
                    let owed = self.thp_resends_owed > 0;
                    let l = pseudo("ThpRetransmission", f, !owed, self.now_ns);
                    self.log.push(l.line());
                    self.history.push(l.clone());
                    if owed {
                        self.thp_resends_owed -= 1;
                        self.inbox.push_back(l);
                    }
                }
                thp::Event::Error(code) => {
                    let f = alloc::vec![("code".to_string(), Value::Int(i64::from(code)))];
                    let l = pseudo("ThpTransportError", f, false, self.now_ns);
                    self.log.push(l.line());
                    self.history.push(l.clone());
                    self.inbox.push_back(l);
                }
                thp::Event::Note(n) => self.log.push(n),
                thp::Event::Message(_sid, id, payload) => self.received(id, &payload),
            }
        }
        let Some(link) = self.thp.as_mut() else {
            return;
        };
        if link.can_send()
            && let Some((sid, id, payload)) = self.out.pop_front()
        {
            link.send(sid, id, &payload);
        }
        if wallet.usb_ready() {
            let tx = link.take_tx();
            if !tx.is_empty() {
                wallet.usb_send(&tx);
            }
        }
    }

    /// Advance the session's clock (the driver's virtual time).
    pub fn tick(&mut self, ns: u64) {
        self.now_ns += ns;
    }

    /// The session's clock: virtual time since it started.
    pub fn clock_ns(&self) -> u64 {
        self.now_ns
    }

    /// Set the session's clock (a session re-created from a run state).
    pub fn set_clock_ns(&mut self, ns: u64) {
        self.now_ns = ns;
    }

    /// Why the session cannot be written into a run state now, if it
    /// cannot: only its settings and clock are kept, so it must hold
    /// nothing in flight (no message queued, half-received or not taken,
    /// no transaction being signed, no log line not yet given out).
    pub fn busy(&self) -> Option<String> {
        if !self.out.is_empty() {
            return Some(format!("{} message(s) queued to send", self.out.len()));
        }
        if !self.rx.is_idle() {
            return Some("a message half received".into());
        }
        if let Some(m) = self.inbox.front() {
            return Some(format!("{} received and not taken", m.name));
        }
        #[cfg(feature = "btc")]
        if self.sign.is_some() {
            return Some("a transaction being signed".into());
        }
        if self.upload.is_some() {
            return Some("a firmware upload".into());
        }
        if !self.log.is_empty() {
            return Some("log lines not given out".into());
        }
        #[cfg(feature = "trezor")]
        if let Some(l) = &self.thp
            && l.save().is_none()
        {
            return Some("a THP message in flight".into());
        }
        None
    }
}

impl Attachment for Session {
    fn pump(&mut self, wallet: &mut dyn Wallet) -> Result<(), String> {
        self.tick(1_000_000);
        #[cfg(feature = "trezor")]
        if self.thp.is_some() {
            self.pump_thp(wallet);
            return Ok(());
        }
        for (id, payload) in self.rx.feed(&wallet.usb_take()) {
            self.received(id, &payload);
        }
        if wallet.usb_ready()
            && let Some((_, id, payload)) = self.out.pop_front()
        {
            wallet.usb_send(&frame(id, &payload));
        }
        Ok(())
    }

    fn describe(&self) -> String {
        "trezor host session".into()
    }

    fn as_any(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn as_any_ref(&self) -> Option<&dyn core::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_reassembles_long_messages() {
        let payload: Vec<u8> = (0..200u8).collect();
        let wire = frame(17, &payload);
        assert_eq!(wire.len(), 4 * 64);
        assert!(wire.starts_with(b"?##\x00\x11\x00\x00\x00\xc8"));
        let mut r = Reassembly::default();
        // In two arbitrary pieces, as a USB take might return them.
        let mut got = r.feed(&wire[..100]);
        assert!(got.is_empty());
        got = r.feed(&wire[100..]);
        assert_eq!(got, alloc::vec![(17, payload)]);
    }

    #[test]
    fn messages_the_schema_lacks_go_by_wire_id() {
        let mut s = Session::new(&schema::SCHEMA);
        s.send_raw(78, alloc::vec![1, 2]);
        assert_eq!(s.out.pop_front(), Some((0, 78, alloc::vec![1, 2])));
        assert!(s.log[0].contains("#78"), "{:?}", s.log);
        s.received(77, &[9; 64]);
        let m = s.take().expect("an unknown message reaches the inbox");
        assert_eq!(m.name, "#77");
        assert_eq!(m.wire_id, 77);
    }

    #[test]
    fn an_upload_answers_the_bootloaders_requests_by_itself() {
        let mut s = Session::new(&schema::SCHEMA);
        let image: Vec<u8> = (0..=255u8).cycle().take(300).collect();
        s.start_upload(image.clone()).unwrap();
        // FirmwareErase {length: 300}.
        assert_eq!(
            s.out.pop_front(),
            Some((0, 6, alloc::vec![0x08, 0xac, 0x02]))
        );
        // FirmwareRequest {offset: 100, length: 50}.
        s.received(8, &[0x08, 100, 0x10, 50]);
        assert!(s.inbox.is_empty());
        let (_, id, payload) = s.out.pop_front().expect("answered");
        assert_eq!(id, 7);
        assert_eq!(payload[..2], [0x0a, 50]);
        assert_eq!(payload[2..], image[100..150]);
        assert!(
            s.log.iter().any(|l| l.contains("<50 bytes at 100>")),
            "{:?}",
            s.log
        );
        assert!(s.busy().is_some());
        // Success ends it and reaches the scenario.
        s.received(2, &[]);
        assert!(s.upload.is_none());
        assert_eq!(s.take().map(|m| m.name), Some("Success".into()));
    }

    #[test]
    fn an_empty_message_is_one_report() {
        let wire = frame(0, &[]);
        assert_eq!(wire.len(), 64);
        let mut r = Reassembly::default();
        assert_eq!(r.feed(&wire), alloc::vec![(0, Vec::new())]);
    }
}
