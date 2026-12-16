//! `specter.smartcard`: the Specter Shield's smartcard slot, with a card
//! running Specter's `MemoryCard` applet in it.
//!
//! Two parts in one device, each a declared stand-in:
//!
//! * **The interface**, an ST8034HN (the Shield's BOM, its schematic
//!   `03_Peripherals.pdf`: U6). Its pins as the firmware drives them:
//!   `cmdvcc` (CMDVCCN, active low: activate the card), `rstin` (RSTIN, the
//!   card's RST once active) and `off` (OFFN, active low: no card or a
//!   fault). Its activation and deactivation sequences, supply selection,
//!   clock divider and fault detection are not modelled: a card is powered
//!   while `cmdvcc` is low, reset while `rstin` is low, and answers to reset
//!   when `rstin` rises. A **stop-gap** for an rsemu part
//!   ([rsemu#307](https://github.com/rsemu/rsemu/issues/307)): the ST8034 is
//!   a part anyone can buy, so it belongs upstream.
//! * **The card**: ISO/IEC 7816-3 at the character level (its ATR, a PPS
//!   exchange, the T=1 block protocol with LRC, chaining, IFS and RESYNCH
//!   S-blocks), over the MCU's USART in Smartcard mode (USART2, `CR3.SCEN`,
//!   on the board's `scard` link), and the **applet at APDU level**: a
//!   protocol-level stand-in for `MemoryCardApplet` of
//!   `cryptoadvance/specter-javacard` (MIT), which runs on an NXP JCOP3 card
//!   whose JavaCard OS cannot be run here. Its secure channel (secp256k1
//!   ECDH with the card's static key, SHA-256 key derivation, AES-256-CBC
//!   with ISO 9797-1 M2 padding, HMAC-SHA256 truncated to 14 bytes, an ECDSA
//!   signature over the channel's opening), its PIN (ten attempts, kept
//!   across power cycles; validated until a lock, a new channel, a deselect
//!   or a power loss) and its 255-byte secret are the applet's, as its
//!   source and Specter's `src/keystore/javacard/` (MIT) define them.
//!
//! The card's static key and every random byte it draws (nonces, `GET
//! RANDOM`) are **minted by the emulator** from the board's `seed`, never a
//! real card's (CLAUDE.md). What the card keeps in its EEPROM (the key, the
//! PIN, the counter, the secret) is device state: in the save state, and
//! across a power cycle of the board.
//!
//! **The slot**: a card is in it from power-on (`inserted = false` for an
//! empty slot) and comes out and goes back in at a person's hand
//! ([`Slot::set`], published as [`SLOT_EXPORT`]; `Wallet::smartcard`): OFFN
//! follows it, and a card pulled while powered stops as at a deactivation
//! (its RAM, the open channel and the PIN's validation, gone; its EEPROM
//! kept). **Not modelled**: the ST8034's own reaction to a card pulled
//! while active (its emergency deactivation, which the MCU sees only as
//! OFFN falling here), the ATR's delay after
//! reset (400 to 40 000 card clocks, ISO/IEC 7816-3 §8.2: answered at once),
//! the card's processing time (answered at once: the JCOP takes tens of
//! milliseconds for an ECDH), waiting-time extensions, the PPS's speed
//! change (the reader asks for none), parity errors and their
//! retransmission (the USART's `NACK` is off in Specter's driver), the
//! JavaCard PIN's internal HMAC (the PIN is compared as given: the same
//! answers), the applet's other commands (`BlindOracle`'s, `Teapot`'s), and
//! GlobalPlatform card management (a non-selected card answers `6E 00`).

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use purecrypto::cipher::{Aes256, Cbc};
use purecrypto::ec::secp256k1::{AffinePoint, Scalar};
use purecrypto::ec::secp256k1_ecdsa::Secp256k1EcdsaPrivateKey;
use purecrypto::hash::{Digest, HmacSha256, Sha256, sha256};
use rsemu_bus::uart::{LinkEnd, Side, links};
use rsemu_core::device::{
    Device, DeviceClass, Export, ExportId, PropertySpec, RealizeCtx, ResetKind, SinkPin,
};
use rsemu_core::host::chardev::CharDevice;
use rsemu_core::machine::validate::{ClassSchema, PortDir, PropSchema};
use rsemu_core::machine::{Bindings, Instance};
use rsemu_core::props::{Props, ValueKind};
use rsemu_core::sched::{Budget, Consumed};
use rsemu_core::state::{ChunkReader, ChunkWriter, Sink, Source};
use rsemu_core::sync::{LockRank, Mutex};
use rsemu_core::wire::{Level, WireId, WireSink, WireSource};

/// The class name a board file writes.
pub const CLASS_NAME: &str = "specter.smartcard";

/// The input pins: CMDVCCN and RSTIN; the output: OFFN.
const CMDVCC: &str = "cmdvcc";
const RSTIN: &str = "rstin";
const OFF: &str = "off";

/// The answer to reset [?]: the form of JCOP's published ATRs (`3B Fx 18
/// 00 00 81 31 FE 45` + historical bytes + TCK: TA1 18, TB1 00, TC1 00, T=1
/// with IFSC 254 and BWI 4 / CWI 5, TA2 absent so the reader may
/// negotiate), with "JCOP3" as its five historical bytes (`T0` = F5). The
/// J3H145's own bytes are not captured here. Built with its check
/// character by [`atr`].
const ATR_BODY: [u8; 14] = [
    0x3B, 0xF5, 0x18, 0x00, 0x00, 0x81, 0x31, 0xFE, 0x45, b'J', b'C', b'O', b'P', b'3',
];

/// The `MemoryCard` applet's AID (Specter `memorycard.py`).
pub const AID: [u8; 6] = [0xB0, 0x0B, 0x51, 0x11, 0xCB, 0x01];

/// Attempts before the PIN is blocked (`SecureApplet.PIN_MAX_COUNTER`).
const PIN_MAX: u8 = 10;
/// The longest PIN the applet takes (`PIN_MAX_LENGTH`).
const PIN_MAX_LEN: usize = 32;
/// The longest secret (`MemoryCardApplet.MAX_DATA_LENGTH`).
const DATA_MAX: usize = 255;
/// The longest plaintext the channel encrypts (`SecureChannel.MAX_LENGTH_PLAIN`).
const PLAIN_MAX: usize = 255 - 32 - 1;
/// The truncated HMAC's length (`SecureChannel.LENGTH_MAC`).
const MAC_LEN: usize = 14;

// ISO/IEC 7816-4 status words.
const SW_OK: u16 = 0x9000;
const SW_WRONG_LENGTH: u16 = 0x6700;
const SW_DATA_INVALID: u16 = 0x6984;
const SW_FILE_NOT_FOUND: u16 = 0x6A82;
const SW_INS_NOT_SUPPORTED: u16 = 0x6D00;
const SW_CLA_NOT_SUPPORTED: u16 = 0x6E00;
const SW_UNKNOWN: u16 = 0x6F00;

// The applet's own codes, inside the secure channel (`SecureApplet`).
const ERR_INVALID_LEN: u16 = 0x0403;
const ERR_INVALID_CMD: u16 = 0x0404;
const ERR_INVALID_SUBCMD: u16 = 0x0405;
const ERR_CARD_LOCKED: u16 = 0x0501;
const ERR_INVALID_PIN: u16 = 0x0502;
const ERR_NO_ATTEMPTS_LEFT: u16 = 0x0503;
const ERR_NOT_INITIALIZED: u16 = 0x0505;
const ERR_PIN_ALREADY_SET: u16 = 0x0506;

/// The ATR with its check character (the XOR of T0 to the last byte).
pub fn atr() -> Vec<u8> {
    let mut a = ATR_BODY.to_vec();
    let tck = a[1..].iter().fold(0, |x, b| x ^ b);
    a.push(tck);
    a
}

/// What the card keeps in its EEPROM.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Eeprom {
    /// The channel's static key (secp256k1, big-endian), minted.
    key: [u8; 32],
    /// The PIN as the host sends it (Specter sends SHA-256 of the PIN).
    pin: Option<Vec<u8>>,
    /// Attempts left.
    tries: u8,
    /// The stored secret.
    data: Vec<u8>,
    /// How many random blocks the card has drawn, for its DRBG.
    drawn: u64,
}

/// The secure channel's keys, while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Channel {
    card_aes: [u8; 32],
    host_aes: [u8; 32],
    card_mac: [u8; 32],
    host_mac: [u8; 32],
    /// The IV: a 16-byte big-endian counter from 0.
    iv: u128,
}

/// The applet: persistent and transient state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Applet {
    eeprom: Eeprom,
    /// The applet is selected (cleared by a reset).
    selected: bool,
    /// The PIN has been presented in this session.
    validated: bool,
    channel: Option<Channel>,
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut h = HmacSha256::new(key);
    for p in parts {
        h = h.chain(p);
    }
    let out = h.finalize();
    let mut o = [0u8; 32];
    o.copy_from_slice(&out[..32]);
    o
}

fn sha(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    let out = h.finalize();
    let mut o = [0u8; 32];
    o.copy_from_slice(&out[..32]);
    o
}

/// The card's static key from the board's seed: SHA-256 of a label and the
/// seed, re-hashed until it is a valid scalar. Minted, never a real card's.
fn mint_key(seed: u64) -> [u8; 32] {
    let mut m = b"wltemu specter smartcard key".to_vec();
    m.extend_from_slice(&seed.to_le_bytes());
    let mut k = sha256(&m);
    while Scalar::from_bytes_be(&k).is_err() || k == [0; 32] {
        k = sha256(&k);
    }
    k
}

/// SEC 1 uncompressed public key of a scalar.
fn public_key(key: &[u8; 32]) -> Option<[u8; 65]> {
    let sec1 = Secp256k1EcdsaPrivateKey::from_bytes(key)
        .ok()?
        .public_key()
        .to_sec1();
    let mut out = [0u8; 65];
    out.copy_from_slice(&sec1[..65]);
    Some(out)
}

/// The x coordinate of `key` times the point `sec1` (`ALG_EC_SVDP_DH_PLAIN`).
fn ecdh(key: &[u8; 32], sec1: &[u8]) -> Option<[u8; 32]> {
    let q = AffinePoint::from_sec1(sec1).ok()?;
    let s = Scalar::from_bytes_be(key).ok()?;
    let p = q.to_projective().mul(&s).to_affine()?;
    Some(p.x_bytes())
}

/// A DER `INTEGER` of a big-endian unsigned value.
fn der_int(v: &[u8]) -> Vec<u8> {
    let mut v = v;
    while v.len() > 1 && v[0] == 0 {
        v = &v[1..];
    }
    let mut out = vec![0x02];
    if v[0] & 0x80 != 0 {
        out.push(v.len() as u8 + 1);
        out.push(0);
    } else {
        out.push(v.len() as u8);
    }
    out.extend_from_slice(v);
    out
}

/// ECDSA over SHA-256 of `data` (`Signature.ALG_ECDSA_SHA_256`), in DER.
fn sign(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    let sig = Secp256k1EcdsaPrivateKey::from_bytes(key)
        .ok()?
        .sign::<Sha256>(data)
        .ok()?
        .to_bytes();
    let (r, s) = (der_int(&sig[..32]), der_int(&sig[32..]));
    let mut out = vec![0x30, (r.len() + s.len()) as u8];
    out.extend_from_slice(&r);
    out.extend_from_slice(&s);
    Some(out)
}

/// ISO/IEC 9797-1 padding method 2 (`ALG_AES_CBC_ISO9797_M2`).
fn pad(data: &[u8]) -> Vec<u8> {
    let mut p = data.to_vec();
    p.push(0x80);
    while !p.len().is_multiple_of(16) {
        p.push(0);
    }
    p
}

/// Undo [`pad`]; `None` when the padding is wrong.
fn unpad(data: &[u8]) -> Option<&[u8]> {
    let end = data.iter().rposition(|&b| b != 0)?;
    (data[end] == 0x80).then(|| &data[..end])
}

fn with_sw(mut data: Vec<u8>, sw: u16) -> Vec<u8> {
    data.extend_from_slice(&sw.to_be_bytes());
    data
}

impl Channel {
    /// `SecureChannel.openChannel`: the four keys from the shared secret.
    fn open(secret: &[u8]) -> Channel {
        Channel {
            card_aes: sha(&[b"card", b"_aes", secret]),
            host_aes: sha(&[b"host", b"_aes", secret]),
            card_mac: sha(&[b"card", b"_mac", secret]),
            host_mac: sha(&[b"host", b"_mac", secret]),
            iv: 0,
        }
    }
}

impl Applet {
    fn new(seed: u64) -> Applet {
        Applet {
            eeprom: Eeprom {
                key: mint_key(seed),
                tries: PIN_MAX,
                ..Eeprom::default()
            },
            ..Applet::default()
        }
    }

    /// The card's reset or power loss: transient state goes.
    fn reset(&mut self) {
        self.selected = false;
        self.validated = false;
        self.channel = None;
    }

    /// 32 bytes of the card's randomness: a counter-mode DRBG keyed by its
    /// static key (deterministic under one seed).
    fn random(&mut self) -> [u8; 32] {
        self.eeprom.drawn += 1;
        sha(&[
            b"wltemu specter smartcard random",
            &self.eeprom.key,
            &self.eeprom.drawn.to_le_bytes(),
        ])
    }

    fn lock(&mut self) {
        if self.eeprom.pin.is_some() {
            self.validated = false;
        }
    }

    fn is_locked(&self) -> bool {
        self.eeprom.pin.is_some() && (self.eeprom.tries == 0 || !self.validated)
    }

    /// `OwnerPIN.check`: an attempt counted before the comparison, the
    /// counter back to its maximum on a match.
    fn check_pin(&mut self, pin: &[u8]) -> bool {
        self.validated = false;
        if self.eeprom.tries == 0 {
            return false;
        }
        self.eeprom.tries -= 1;
        if self.eeprom.pin.as_deref() == Some(pin) {
            self.eeprom.tries = PIN_MAX;
            self.validated = true;
            true
        } else {
            false
        }
    }

    /// `OwnerPIN.update`: a new PIN, the counter reset, not validated.
    fn update_pin(&mut self, pin: &[u8]) {
        self.eeprom.pin = Some(pin.to_vec());
        self.eeprom.tries = PIN_MAX;
        self.validated = false;
    }

    /// One command APDU, one response APDU (data and status word).
    fn apdu(&mut self, apdu: &[u8]) -> Vec<u8> {
        if apdu.len() < 4 {
            return with_sw(Vec::new(), SW_WRONG_LENGTH);
        }
        let (cla, ins, p1) = (apdu[0], apdu[1], apdu[2]);
        let data: &[u8] = match apdu.get(4) {
            Some(&lc) if apdu.len() > 5 => {
                let lc = usize::from(lc);
                match apdu.get(5..5 + lc) {
                    Some(d) => d,
                    None => return with_sw(Vec::new(), SW_WRONG_LENGTH),
                }
            }
            _ => &[],
        };
        // SELECT by name.
        if cla & 0xFC == 0x00 && ins == 0xA4 && p1 == 0x04 {
            // Selecting deselects first (`SecureApplet.deselect`: the PIN
            // is reset; transient arrays are cleared on deselect).
            self.reset();
            if data == AID {
                self.selected = true;
                return with_sw(Vec::new(), SW_OK);
            }
            return with_sw(Vec::new(), SW_FILE_NOT_FOUND);
        }
        if !self.selected {
            return with_sw(Vec::new(), SW_CLA_NOT_SUPPORTED);
        }
        if cla != 0xB0 {
            return with_sw(Vec::new(), SW_INS_NOT_SUPPORTED);
        }
        match ins {
            // GET_RANDOM
            0xB1 => with_sw(self.random().to_vec(), SW_OK),
            // GET_CARD_PUBKEY
            0xB2 => match public_key(&self.eeprom.key) {
                Some(p) => with_sw(p.to_vec(), SW_OK),
                None => with_sw(Vec::new(), SW_UNKNOWN),
            },
            // OPEN_SECURE_CHANNEL in SS, ES and EE modes.
            0xB3..=0xB5 => {
                self.lock();
                match self.open_channel(ins, data) {
                    Ok(r) => with_sw(r, SW_OK),
                    Err(sw) => with_sw(Vec::new(), sw),
                }
            }
            // SECURE_MESSAGE
            0xB6 => match self.secure_message(data) {
                Ok(r) => with_sw(r, SW_OK),
                Err(sw) => {
                    self.channel = None;
                    self.lock();
                    with_sw(Vec::new(), sw)
                }
            },
            // CLOSE_CHANNEL
            0xB7 => {
                self.lock();
                self.channel = None;
                with_sw(Vec::new(), SW_OK)
            }
            _ => with_sw(Vec::new(), SW_INS_NOT_SUPPORTED),
        }
    }

    /// Open the channel; the answer is the card's part, its HMAC and its
    /// signature over both (`SecureApplet.openChannel*`).
    fn open_channel(&mut self, ins: u8, data: &[u8]) -> Result<Vec<u8>, u16> {
        let want = if ins == 0xB3 { 65 + 32 } else { 65 };
        if data.len() != want {
            return Err(SW_WRONG_LENGTH);
        }
        let host = &data[..65];
        let mut out = match ins {
            0xB3 | 0xB4 => {
                let x = ecdh(&self.eeprom.key, host).ok_or(SW_UNKNOWN)?;
                let nonce = self.random();
                let secret = if ins == 0xB3 {
                    sha(&[&x, &data[65..], &nonce])
                } else {
                    sha(&[&x, &nonce])
                };
                self.channel = Some(Channel::open(&secret));
                nonce.to_vec()
            }
            _ => {
                let mut eph = self.random();
                while Scalar::from_bytes_be(&eph).is_err() || eph == [0; 32] {
                    eph = sha256(&eph);
                }
                let x = ecdh(&eph, host).ok_or(SW_UNKNOWN)?;
                self.channel = Some(Channel::open(&sha(&[&x])));
                public_key(&eph).ok_or(SW_UNKNOWN)?.to_vec()
            }
        };
        let ch = self.channel.as_ref().expect("just opened");
        let mac = hmac(&ch.card_mac, &[&out]);
        out.extend_from_slice(&mac[..MAC_LEN]);
        let sig = sign(&self.eeprom.key, &out).ok_or(SW_UNKNOWN)?;
        out.extend_from_slice(&sig);
        Ok(out)
    }

    /// `SecureApplet.handleSecureMessage`: check and decrypt, run, encrypt
    /// and authenticate the answer. An `Err` closes the channel.
    fn secure_message(&mut self, ct: &[u8]) -> Result<Vec<u8>, u16> {
        let Some(ch) = self.channel.clone() else {
            // No keys: the card's are random, so the MAC fails.
            return Err(SW_DATA_INVALID);
        };
        if ct.len() < 16 + MAC_LEN || !(ct.len() - MAC_LEN).is_multiple_of(16) {
            return Err(SW_DATA_INVALID);
        }
        let (body, tag) = ct.split_at(ct.len() - MAC_LEN);
        let iv = ch.iv.to_be_bytes();
        if hmac(&ch.host_mac, &[&iv, body])[..MAC_LEN] != *tag {
            return Err(SW_DATA_INVALID);
        }
        let mut plain = body.to_vec();
        Cbc::new(Aes256::new(&ch.host_aes), &iv)
            .decrypt(&mut plain)
            .map_err(|_| SW_DATA_INVALID)?;
        let plain = unpad(&plain).ok_or(SW_UNKNOWN)?.to_vec();
        let answer = self.command(&plain);
        if answer.len() > PLAIN_MAX {
            return Err(SW_DATA_INVALID);
        }
        let ch = self.channel.as_mut().ok_or(SW_DATA_INVALID)?;
        let mut out = pad(&answer);
        Cbc::new(Aes256::new(&ch.card_aes), &iv)
            .encrypt(&mut out)
            .map_err(|_| SW_UNKNOWN)?;
        ch.iv = ch.iv.wrapping_add(1);
        let mac = hmac(&ch.card_mac, &[&iv, &out]);
        out.extend_from_slice(&mac[..MAC_LEN]);
        Ok(out)
    }

    /// A command inside the channel: its answer, a two-byte code first.
    fn command(&mut self, buf: &[u8]) -> Vec<u8> {
        let code = |c: u16| c.to_be_bytes().to_vec();
        if buf.len() < 2 {
            return code(ERR_INVALID_LEN);
        }
        let (cmd, sub, rest) = (buf[0], buf[1], &buf[2..]);
        match (cmd, sub) {
            // ECHO
            (0x00, 0x00) => {
                let mut r = code(SW_OK);
                r.extend_from_slice(rest);
                r
            }
            // RAND
            (0x01, 0x00) => {
                let mut r = code(SW_OK);
                r.extend_from_slice(&self.random());
                r
            }
            (0x00 | 0x01, _) => code(ERR_INVALID_SUBCMD),
            (0x03, _) => {
                let mut r = code(self.pin_command(sub, rest));
                if sub == 0x00 {
                    // The status: three bytes after the code.
                    r.extend_from_slice(&self.pin_status());
                }
                r
            }
            // MemoryCardApplet's storage.
            (0x05, _) => {
                if self.is_locked() {
                    return code(ERR_CARD_LOCKED);
                }
                match sub {
                    0x01 => {
                        if rest.len() > DATA_MAX {
                            return code(SW_WRONG_LENGTH);
                        }
                        self.eeprom.data = rest.to_vec();
                    }
                    0x00 => {}
                    _ => return code(ERR_INVALID_SUBCMD),
                }
                let mut r = code(SW_OK);
                r.extend_from_slice(&self.eeprom.data);
                r
            }
            _ => code(ERR_INVALID_CMD),
        }
    }

    /// `(attempts left, maximum, status)`: 0 no PIN, 1 locked, 2 unlocked,
    /// 3 blocked.
    fn pin_status(&self) -> [u8; 3] {
        match &self.eeprom.pin {
            None => [PIN_MAX, PIN_MAX, 0],
            Some(_) if self.eeprom.tries == 0 => [0, PIN_MAX, 3],
            Some(_) => [
                self.eeprom.tries,
                PIN_MAX,
                if self.validated { 2 } else { 1 },
            ],
        }
    }

    /// `SecureApplet.processPinCommand`: the code it answers with.
    fn pin_command(&mut self, sub: u8, rest: &[u8]) -> u16 {
        match sub {
            0x00 => SW_OK,
            // UNLOCK
            0x01 => {
                if self.eeprom.pin.is_none() {
                    ERR_NOT_INITIALIZED
                } else if rest.len() > PIN_MAX_LEN {
                    ERR_INVALID_LEN
                } else if self.eeprom.tries == 0 {
                    ERR_NO_ATTEMPTS_LEFT
                } else if !self.check_pin(rest) {
                    ERR_INVALID_PIN
                } else {
                    SW_OK
                }
            }
            // LOCK
            0x02 => {
                self.lock();
                SW_OK
            }
            // CHANGE: len(old) old len(new) new
            0x03 => {
                if rest.len() < 2 {
                    return ERR_INVALID_LEN;
                }
                let old_len = usize::from(rest[0]);
                let Some(&new_len) = rest.get(1 + old_len) else {
                    return ERR_INVALID_LEN;
                };
                let new_len = usize::from(new_len);
                if rest.len() != 2 + old_len + new_len
                    || old_len > PIN_MAX_LEN
                    || new_len > PIN_MAX_LEN
                {
                    return ERR_INVALID_LEN;
                }
                if self.eeprom.pin.is_none() {
                    return ERR_NOT_INITIALIZED;
                }
                let (old, new) = (&rest[1..1 + old_len], &rest[2 + old_len..]);
                if !self.check_pin(old) {
                    return ERR_INVALID_PIN;
                }
                self.update_pin(new);
                self.check_pin(new);
                SW_OK
            }
            // SET
            0x04 => {
                if self.eeprom.pin.is_some() {
                    ERR_PIN_ALREADY_SET
                } else if rest.len() > PIN_MAX_LEN {
                    ERR_INVALID_LEN
                } else {
                    self.update_pin(rest);
                    if self.check_pin(rest) {
                        SW_OK
                    } else {
                        ERR_INVALID_PIN
                    }
                }
            }
            // UNSET
            0x05 => {
                if self.eeprom.pin.is_some() {
                    if rest.len() > PIN_MAX_LEN {
                        return ERR_INVALID_LEN;
                    }
                    if !self.check_pin(rest) {
                        return ERR_INVALID_PIN;
                    }
                    self.eeprom.pin = None;
                    self.eeprom.tries = PIN_MAX;
                    self.validated = false;
                }
                SW_OK
            }
            _ => ERR_INVALID_SUBCMD,
        }
    }
}

// ---------------------------------------------------------------------------
// ISO/IEC 7816-3: the card's side of the line
// ---------------------------------------------------------------------------

/// Where the card's side of the protocol is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    /// No power, or held in reset: the line is ignored.
    #[default]
    Off,
    /// The ATR is out; a PPS may come before the first block.
    AfterAtr,
    /// T=1 blocks.
    Blocks,
}

/// The card's T=1 state (ISO/IEC 7816-3 §11).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct T1 {
    phase: Phase,
    /// Bytes from the reader not yet a whole block (or PPS).
    rx: Vec<u8>,
    /// N(S) the card sends next.
    ns: u8,
    /// N(S) the card expects from the reader next.
    nr: u8,
    /// The reader's IFSD: the longest INF the card may send.
    ifsd: usize,
    /// A command APDU being chained in.
    apdu: Vec<u8>,
    /// The rest of a response being chained out.
    out: Vec<u8>,
    /// The last block the card sent, for a retransmission.
    last: Vec<u8>,
}

fn lrc(b: &[u8]) -> u8 {
    b.iter().fold(0, |a, b| a ^ b)
}

fn block(pcb: u8, inf: &[u8]) -> Vec<u8> {
    let mut b = vec![0x00, pcb, inf.len() as u8];
    b.extend_from_slice(inf);
    b.push(lrc(&b));
    b
}

impl T1 {
    fn powered_reset(&mut self) {
        *self = T1 {
            phase: Phase::AfterAtr,
            ifsd: 32,
            ..T1::default()
        };
    }

    /// Bytes from the reader; whatever the card answers is appended to `tx`.
    fn input(&mut self, bytes: &[u8], applet: &mut Applet, tx: &mut VecDeque<u8>) {
        if self.phase == Phase::Off {
            return;
        }
        self.rx.extend_from_slice(bytes);
        loop {
            if self.phase == Phase::AfterAtr && self.rx.first() == Some(&0xFF) {
                // PPS: PPSS PPS0 [PPS1..3] PCK. Accepted as asked: the
                // answer echoes the request (§9.3).
                let Some(&pps0) = self.rx.get(1) else {
                    return;
                };
                let len = 3 + (pps0 >> 4 & 0x7).count_ones() as usize;
                if self.rx.len() < len {
                    return;
                }
                let req: Vec<u8> = self.rx.drain(..len).collect();
                if lrc(&req) == 0 {
                    tx.extend(&req);
                }
                self.phase = Phase::Blocks;
                continue;
            }
            // A block: NAD PCB LEN INF LRC.
            let Some(&len) = self.rx.get(2) else {
                return;
            };
            let total = 3 + usize::from(len) + 1;
            if self.rx.len() < total {
                return;
            }
            self.phase = Phase::Blocks;
            let b: Vec<u8> = self.rx.drain(..total).collect();
            if lrc(&b) != 0 || len == 0xFF {
                // EDC error: R-block asking for it again.
                self.send(tx, block(0x81 | (self.nr << 4), &[]));
                continue;
            }
            self.block(b[1], &b[3..3 + usize::from(len)], applet, tx);
        }
    }

    fn send(&mut self, tx: &mut VecDeque<u8>, b: Vec<u8>) {
        tx.extend(&b);
        self.last = b;
    }

    /// Send the next I-block of the response in `out`.
    fn send_chunk(&mut self, tx: &mut VecDeque<u8>) {
        let n = self.out.len().min(self.ifsd.max(1));
        let more = n < self.out.len();
        let inf: Vec<u8> = self.out.drain(..n).collect();
        let pcb = (self.ns << 6) | if more { 0x20 } else { 0 };
        self.ns ^= 1;
        self.send(tx, block(pcb, &inf));
    }

    fn block(&mut self, pcb: u8, inf: &[u8], applet: &mut Applet, tx: &mut VecDeque<u8>) {
        match pcb & 0xC0 {
            // R-block
            0x80 => {
                let nr = (pcb >> 4) & 1;
                if pcb & 0x0F == 0 && !self.out.is_empty() && nr == self.ns {
                    // The reader took a chained part: the next one.
                    self.send_chunk(tx);
                } else {
                    // An error, or a repeat request: the last block again.
                    let last = self.last.clone();
                    tx.extend(&last);
                }
            }
            // S-block
            0xC0 => match pcb {
                // IFS request: the reader's IFSD.
                0xC1 if inf.len() == 1 && inf[0] != 0 && inf[0] != 0xFF => {
                    self.ifsd = usize::from(inf[0]);
                    self.send(tx, block(0xE1, inf));
                }
                // RESYNCH request.
                0xC0 => {
                    self.ns = 0;
                    self.nr = 0;
                    self.apdu.clear();
                    self.out.clear();
                    self.ifsd = 32;
                    self.send(tx, block(0xE0, &[]));
                }
                // ABORT request: the chain is dropped.
                0xC2 => {
                    self.apdu.clear();
                    self.out.clear();
                    self.send(tx, block(0xE2, &[]));
                }
                // WTX response and anything else: nothing to say.
                _ => {}
            },
            // I-block
            _ => {
                let ns = (pcb >> 6) & 1;
                let more = pcb & 0x20 != 0;
                if ns != self.nr {
                    // Not the expected one: ask for it.
                    self.send(tx, block(0x82 | (self.nr << 4), &[]));
                    return;
                }
                self.nr ^= 1;
                self.apdu.extend_from_slice(inf);
                if more {
                    self.send(tx, block(0x80 | (self.nr << 4), &[]));
                    return;
                }
                let apdu = core::mem::take(&mut self.apdu);
                self.out = applet.apdu(&apdu);
                self.send_chunk(tx);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// the device
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct State {
    applet: Applet,
    t1: T1,
    /// CMDVCCN and RSTIN as the MCU drives them.
    cmdvcc_low: bool,
    rstin_high: bool,
    /// A card is in the slot.
    inserted: bool,
    /// Bytes on their way to the MCU.
    tx: VecDeque<u8>,
}

impl State {
    fn powered(&self) -> bool {
        self.inserted && self.cmdvcc_low
    }

    fn running(&self) -> bool {
        self.powered() && self.rstin_high
    }

    /// A pin moved: power, reset, the answer to reset.
    fn pins(&mut self, cmdvcc_low: bool, rstin_high: bool) {
        let was_running = self.running();
        self.cmdvcc_low = cmdvcc_low;
        self.rstin_high = rstin_high;
        self.edge(was_running);
    }

    /// The card pushed in or pulled out.
    fn plug(&mut self, inserted: bool) {
        let was_running = self.running();
        self.inserted = inserted;
        self.edge(was_running);
    }

    /// The card starts or stops if it is running now and was not, or the
    /// other way round.
    fn edge(&mut self, was_running: bool) {
        let running = self.running();
        if running && !was_running {
            // RST rose on a powered card (or power came with RST high):
            // a cold or warm reset, then the ATR.
            self.applet.reset();
            self.t1.powered_reset();
            self.tx.clear();
            self.tx.extend(atr());
        } else if !running && was_running {
            // Reset or deactivation: the card stops; RAM goes.
            self.applet.reset();
            self.t1 = T1::default();
            self.tx.clear();
        }
    }
}

struct Pin {
    card: Arc<Card>,
    which: u8,
}

impl fmt::Debug for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("smartcard pin")
    }
}

impl WireSink for Pin {
    fn set_level(&self, _src: WireId, _line: u32, level: Level) {
        let mut s = self.card.state.lock();
        let (mut low, mut high) = (s.cmdvcc_low, s.rstin_high);
        if self.which == 0 {
            low = level == Level::Low;
        } else {
            high = level == Level::High;
        }
        s.pins(low, high);
    }
}

#[derive(Debug)]
struct Card {
    state: Mutex<State>,
}

/// Where the device publishes its [`Slot`], for the board to reach the
/// card slot by (an [`Export::Opaque`]: the contract is this module's).
pub const SLOT_EXPORT: ExportId = ExportId(0x5343);

/// The card slot as a person handles it: a card pushed in or pulled out.
pub struct Slot {
    card: Arc<Card>,
    off: Arc<Mutex<Option<WireSource>>>,
}

impl fmt::Debug for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("smartcard slot")
    }
}

impl Slot {
    /// Whether a card is in the slot.
    pub fn inserted(&self) -> bool {
        self.card.state.lock().inserted
    }

    /// Push the card in (`true`) or pull it out, at the current instant:
    /// OFFN follows. A card pulled while running stops as at a
    /// deactivation; one pushed in while CMDVCCN is low and RSTIN high
    /// powers up and answers to reset at once.
    pub fn set(&self, inserted: bool) {
        self.card.state.lock().plug(inserted);
        drive_off(&self.card, &self.off);
    }
}

/// OFFN: high with a card in (and no fault: none is modelled).
fn drive_off(card: &Card, off: &Mutex<Option<WireSource>>) {
    let inserted = card.state.lock().inserted;
    let out = off.lock().clone();
    if let Some(out) = out {
        out.set(Level::from_bool(inserted));
    }
}

/// The device.
pub struct SmartCard {
    card: Arc<Card>,
    line: Arc<LinkEnd>,
    cmdvcc: Arc<Pin>,
    rstin: Arc<Pin>,
    off: Arc<Mutex<Option<WireSource>>>,
    slot: Arc<Slot>,
}

impl fmt::Debug for SmartCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmartCard").finish_non_exhaustive()
    }
}

impl SmartCard {
    fn new(props: &Props) -> rsemu_core::Result<SmartCard> {
        let mut r = props.reader();
        let link = r.require_str("link")?.to_string();
        let side = r.or_enum("side", "b", &["a", "b"])?;
        let seed = r.or("seed", 0x7363_6172_645f_6b65u64)?;
        let inserted = r.or("inserted", true)?;
        r.finish()?;
        let side = Side::parse(side).unwrap_or(Side::B);
        let card = Arc::new(Card {
            state: Mutex::with_rank(
                LockRank::DEVICE,
                State {
                    applet: Applet::new(seed),
                    inserted,
                    ..State::default()
                },
            ),
        });
        let off = Arc::new(Mutex::with_rank(LockRank::LEAF, None));
        Ok(SmartCard {
            slot: Arc::new(Slot {
                card: Arc::clone(&card),
                off: Arc::clone(&off),
            }),
            cmdvcc: Arc::new(Pin {
                card: Arc::clone(&card),
                which: 0,
            }),
            rstin: Arc::new(Pin {
                card: Arc::clone(&card),
                which: 1,
            }),
            card,
            line: links::attach(props, &link)?.end(side),
            off,
        })
    }

    /// OFFN: high with a card in (and no fault: none is modelled).
    fn drive_off(&self) {
        drive_off(&self.card, &self.off);
    }

    fn pump(&self) {
        let mut buf = [0u8; 256];
        let out: Vec<u8> = {
            let mut guard = self.card.state.lock();
            let s = &mut *guard;
            loop {
                let n = self.line.read(&mut buf);
                if n == 0 {
                    break;
                }
                s.t1.input(&buf[..n], &mut s.applet, &mut s.tx);
            }
            s.tx.iter().copied().collect()
        };
        if out.is_empty() {
            return;
        }
        // Outside the lock: the far end may answer at once.
        let sent = self.line.write(&out);
        let mut s = self.card.state.lock();
        let sent = sent.min(s.tx.len());
        s.tx.drain(..sent);
    }
}

static CLASS: DeviceClass = DeviceClass {
    name: CLASS_NAME,
    version: 1,
    summary: "the Specter Shield's smartcard slot: an ST8034HN's pins (stop-gap) and a card \
              running Specter's MemoryCard applet (APDU-level stand-in) over T=1",
    properties: &[
        PropertySpec {
            name: "link",
            kind: ValueKind::Str,
            required: true,
            summary: "the serial link to the MCU's USART in Smartcard mode, by name",
        },
        PropertySpec {
            name: "side",
            kind: ValueKind::Str,
            required: false,
            summary: "which end of the link this is (default \"b\")",
        },
        PropertySpec {
            name: "seed",
            kind: ValueKind::Uint,
            required: false,
            summary: "mints the card's static key and its randomness (by the emulator)",
        },
        PropertySpec {
            name: "inserted",
            kind: ValueKind::Bool,
            required: false,
            summary: "a card is in the slot (default true)",
        },
    ],
    construct: |props| Ok(Box::new(SmartCard::new(props)?)),
};

/// The layout of the save state.
const STATE_TAG: u32 = 1;

impl Device for SmartCard {
    fn class(&self) -> &'static DeviceClass {
        &CLASS
    }

    fn realize(&self, _ctx: &mut RealizeCtx<'_>) -> rsemu_core::Result<()> {
        Ok(())
    }

    fn reset(&self, kind: ResetKind) {
        if kind.is_power_on() {
            let mut s = self.card.state.lock();
            // The board's power: the card loses its RAM, keeps its EEPROM.
            s.applet.reset();
            s.t1 = T1::default();
            s.tx.clear();
        }
    }

    fn export(&self, which: ExportId) -> Option<Export> {
        (which == SLOT_EXPORT).then(|| Export::Opaque(Arc::clone(&self.slot) as _))
    }

    fn sink(&self, port: &str, _sources: &[WireId]) -> Option<SinkPin> {
        let pin = match port {
            CMDVCC => &self.cmdvcc,
            RSTIN => &self.rstin,
            _ => return None,
        };
        Some(SinkPin {
            sink: Arc::clone(pin) as Arc<dyn WireSink>,
            line: 0,
        })
    }

    fn connect(&self, port: &str, source: WireSource) -> rsemu_core::Result<()> {
        if port != OFF {
            return Err(rsemu_core::Error::Config {
                at: port.to_string(),
                message: "the slot drives one pin, `off` (the ST8034's OFFN)".to_string(),
            });
        }
        *self.off.lock() = Some(source);
        Ok(())
    }

    fn announce(&self, _port: &str) {
        self.drive_off();
    }

    fn is_runnable(&self) -> bool {
        true
    }

    fn run(&self, budget: Budget) -> Consumed {
        self.pump();
        Consumed::new(budget.ticks)
    }

    fn save(&self, w: &mut ChunkWriter<'_>) -> rsemu_core::Result<()> {
        {
            let s = self.card.state.lock();
            w.write_u32(STATE_TAG)?;
            let a = &s.applet;
            w.write_bytes(&a.eeprom.key)?;
            w.write_bool(a.eeprom.pin.is_some())?;
            w.write_bytes(a.eeprom.pin.as_deref().unwrap_or(&[]))?;
            w.write_u8(a.eeprom.tries)?;
            w.write_bytes(&a.eeprom.data)?;
            w.write_u64(a.eeprom.drawn)?;
            w.write_bool(a.selected)?;
            w.write_bool(a.validated)?;
            w.write_bool(a.channel.is_some())?;
            if let Some(c) = &a.channel {
                w.write_bytes(&c.card_aes)?;
                w.write_bytes(&c.host_aes)?;
                w.write_bytes(&c.card_mac)?;
                w.write_bytes(&c.host_mac)?;
                w.write_bytes(&c.iv.to_be_bytes())?;
            }
            let t = &s.t1;
            w.write_u8(match t.phase {
                Phase::Off => 0,
                Phase::AfterAtr => 1,
                Phase::Blocks => 2,
            })?;
            w.write_bytes(&t.rx)?;
            w.write_u8(t.ns)?;
            w.write_u8(t.nr)?;
            w.write_u32(t.ifsd as u32)?;
            w.write_bytes(&t.apdu)?;
            w.write_bytes(&t.out)?;
            w.write_bytes(&t.last)?;
            w.write_bool(s.cmdvcc_low)?;
            w.write_bool(s.rstin_high)?;
            w.write_bool(s.inserted)?;
            let tx: Vec<u8> = s.tx.iter().copied().collect();
            w.write_bytes(&tx)?;
        }
        // What the MCU sent and the card has not read yet.
        rsemu_bus::uart::save_in_flight(Some(&self.line), w)
    }

    fn load(&self, r: &mut ChunkReader<'_>) -> rsemu_core::Result<()> {
        let bad =
            |what: &str| rsemu_core::Error::State(alloc::format!("a smartcard snapshot {what}"));
        if r.read_u32()? != STATE_TAG {
            return Err(bad("of another layout"));
        }
        let arr = |b: &[u8]| -> rsemu_core::Result<[u8; 32]> {
            b.try_into()
                .map_err(|_| bad("with a key of the wrong length"))
        };
        let key = arr(r.read_bytes()?)?;
        let has_pin = r.read_bool()?;
        let pin = r.read_bytes()?.to_vec();
        let tries = r.read_u8()?;
        let data = r.read_bytes()?.to_vec();
        let drawn = r.read_u64()?;
        let selected = r.read_bool()?;
        let validated = r.read_bool()?;
        let channel = if r.read_bool()? {
            let card_aes = arr(r.read_bytes()?)?;
            let host_aes = arr(r.read_bytes()?)?;
            let card_mac = arr(r.read_bytes()?)?;
            let host_mac = arr(r.read_bytes()?)?;
            let iv: [u8; 16] = r
                .read_bytes()?
                .try_into()
                .map_err(|_| bad("with an IV of the wrong length"))?;
            Some(Channel {
                card_aes,
                host_aes,
                card_mac,
                host_mac,
                iv: u128::from_be_bytes(iv),
            })
        } else {
            None
        };
        let phase = match r.read_u8()? {
            0 => Phase::Off,
            1 => Phase::AfterAtr,
            2 => Phase::Blocks,
            _ => return Err(bad("in an unknown phase")),
        };
        let t1 = T1 {
            phase,
            rx: r.read_bytes()?.to_vec(),
            ns: r.read_u8()? & 1,
            nr: r.read_u8()? & 1,
            ifsd: r.read_u32()? as usize,
            apdu: r.read_bytes()?.to_vec(),
            out: r.read_bytes()?.to_vec(),
            last: r.read_bytes()?.to_vec(),
        };
        let cmdvcc_low = r.read_bool()?;
        let rstin_high = r.read_bool()?;
        let inserted = r.read_bool()?;
        let tx = r.read_bytes()?.iter().copied().collect();
        rsemu_bus::uart::load_in_flight(Some(&self.line), r)?;
        let mut s = self.card.state.lock();
        *s = State {
            applet: Applet {
                eeprom: Eeprom {
                    key,
                    pin: has_pin.then_some(pin),
                    tries,
                    data,
                    drawn,
                },
                selected,
                validated,
                channel,
            },
            t1,
            cmdvcc_low,
            rstin_high,
            inserted,
            tx,
        };
        drop(s);
        // OFFN as the loaded slot has it (a card taken out before the save).
        self.drive_off();
        Ok(())
    }
}

impl Instance for SmartCard {}

/// Add the class to a build.
pub fn install(
    registry: &mut rsemu_core::Registry,
    classes: &mut rsemu_core::machine::validate::ClassTable,
    bindings: &mut Bindings,
) -> rsemu_core::Result<()> {
    registry.add(&CLASS)?;
    classes.insert(
        ClassSchema::new(CLASS_NAME)
            .prop(PropSchema::new("link", ValueKind::Str).required())
            .prop(PropSchema::new("side", ValueKind::Str).values(&["a", "b"]))
            .prop(PropSchema::new("seed", ValueKind::Uint))
            .prop(PropSchema::new("inserted", ValueKind::Bool))
            .port(CMDVCC, PortDir::In)
            .port(RSTIN, PortDir::In)
            .port(OFF, PortDir::Out),
    );
    bindings.bind(CLASS_NAME, |props| Ok(Arc::new(SmartCard::new(props)?)))
}

#[cfg(test)]
mod tests;
