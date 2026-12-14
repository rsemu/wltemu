//! The host side of the Trezor Host Protocol (THP), the only protocol the
//! Safe 7 speaks on USB: a channel, a Noise handshake, pairing, and then the
//! usual protobuf messages, encrypted.
//!
//! Learned black-box (docs/wallets/trezor.md, *Safe 7: THP*): from the code
//! of the published images (the frozen MicroPython bytecode of Safe 7
//! 2.11.1's `trezor/wire/thp/*` and `apps/thp/*`, disassembled with
//! MicroPython's own MIT-licensed bytecode format; the protobuf definitions
//! from 2.13.1's Rust message tables, as `tools/trezor-schema` reads them),
//! and from what the running firmware answers. Trezor's source, its THP
//! specification and trezorlib are not read (CLAUDE.md). The public
//! standards it builds on are: The Noise Protocol Framework (rev. 34), RFC
//! 7748 (X25519), NIST SP 800-38D (AES-GCM), FIPS 180-4 (SHA-256/512), RFC
//! 2104 (HMAC), RFC 9380 §6.7.1 (Elligator 2) and the CPace draft
//! (draft-irtf-cfrg-cpace) for the generator string.
//!
//! # Framing (from the image's code)
//!
//! 64-byte packets. An initiation packet is `ctrl` (u8), the channel id
//! (u16, big-endian), the length of what follows (u16, big-endian), then the
//! payload and a CRC-32 (ISO 3309, as zlib's, big-endian) of everything
//! before it, header included; continuation packets are `0x80`, the channel
//! id, then the next 61 bytes. `ctrl`: `0x00` handshake init request, `0x01`
//! its response, `0x02` completion request, `0x03` its response, `0x04`
//! encrypted transport, `0x20` an ACK, `0x40` channel allocation request
//! and `0x41` its response, `0x42` an error, `0x43`/`0x44` ping and pong;
//! bit 4 (`0x10`) is the sequence bit and bit 3 (`0x08`) the ACK bit. A `?`
//! (`0x3F`, the old protocol) is answered `Failure InvalidProtocol`.
//!
//! Channel allocation goes on the broadcast channel `0xFFFF`: an 8-byte
//! nonce; the answer is the nonce, the new channel id and the device's
//! `ThpDeviceProperties`, which are the handshake's prologue.
//!
//! Every message on a channel (handshake or transport) carries the sender's
//! sequence bit and is acknowledged with an ACK whose ACK bit is that
//! sequence bit; a sender waits for the ACK before its next message, and
//! retransmits until it comes (alternating-bit protocol).
//!
//! # Handshake
//!
//! `Noise_XX_25519_AESGCM_SHA256`, the host the initiator, the device's
//! properties the prologue (h = SHA-256(name ‖ properties)). The device's
//! static key travels *masked*: it sends `X25519(SHA-256(s ‖ e), s)` in
//! place of `s` and mixes `X25519(SHA-256(s ‖ e), DH(s, e_host))` for `es`.
//! The host's first payload is one byte (bit 0: "try to unlock"); its
//! third is a `ThpHandshakeCompletionReqNoisePayload`. The keys of the
//! split are (host to device, device to host); each direction's nonce
//! counts from 0, and the device's first transport nonce is 1 (its 0
//! encrypted the one-byte pairing state of the completion response).
//! AES-GCM's IV is four zero bytes and the 64-bit nonce, big-endian.
//!
//! # Transport and pairing
//!
//! A transport payload decrypts to the session id (u8), the message type
//! (u16, big-endian) and the protobuf message. Session 0 is seedless.
//! Until it is paired a channel takes only the pairing messages (wire
//! types 1008 to 1041); the device offers code entry: the host's
//! challenge, the device's commitment, a six-digit code on its screen
//! that the user types into the host, and CPace over it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use purecrypto::cipher::{Aes256, Gcm};
use purecrypto::ec::x25519::{BASE_POINT, x25519};
use purecrypto::hash::{Digest, HmacSha256, Sha256, Sha512};

use crate::drive::proto::{Field, Message, Ty};

/// The broadcast channel id.
pub const BROADCAST: u16 = 0xFFFF;
/// `ctrl` values (the sequence and ACK bits clear).
pub mod ctrl {
    /// Handshake init request.
    pub const INIT_REQ: u8 = 0x00;
    /// Handshake init response.
    pub const INIT_RES: u8 = 0x01;
    /// Handshake completion request.
    pub const COMP_REQ: u8 = 0x02;
    /// Handshake completion response.
    pub const COMP_RES: u8 = 0x03;
    /// Encrypted transport.
    pub const ENCRYPTED: u8 = 0x04;
    /// An ACK.
    pub const ACK: u8 = 0x20;
    /// Channel allocation request.
    pub const ALLOC_REQ: u8 = 0x40;
    /// Channel allocation response.
    pub const ALLOC_RES: u8 = 0x41;
    /// A transport error.
    pub const ERROR: u8 = 0x42;
    /// Ping.
    pub const PING: u8 = 0x43;
    /// Pong.
    pub const PONG: u8 = 0x44;
    /// A continuation packet.
    pub const CONT: u8 = 0x80;
    /// The sequence bit.
    pub const SEQ: u8 = 0x10;
    /// The ACK bit.
    pub const ACK_BIT: u8 = 0x08;
}

/// The Noise protocol name, zero-padded to the hash's length.
pub const PROTOCOL_NAME: &[u8; 32] = b"Noise_XX_25519_AESGCM_SHA256\0\0\0\0";

/// `ThpPairingMethod`: code entry.
pub const PAIRING_CODE_ENTRY: i64 = 2;

const PACKET: usize = 64;

/// THP's own messages, as 2.13.1's Rust tables define them (names, wire
/// types, field numbers and types; `tools/trezor-schema`). The pairing
/// method is a plain number here (`ThpPairingMethod`: 1 skip, 2 code entry,
/// 3 QR code, 4 NFC; the frozen enum module of 2.11.1).
pub static MESSAGES: &[Message] = &[
    Message {
        name: "ThpCreateNewSession",
        wire_id: Some(1000),
        fields: &[
            Field {
                name: "passphrase",
                tag: 1,
                ty: Ty::Str,
                repeated: false,
            },
            Field {
                name: "on_device",
                tag: 2,
                ty: Ty::Bool,
                repeated: false,
            },
            Field {
                name: "derive_cardano",
                tag: 3,
                ty: Ty::Bool,
                repeated: false,
            },
        ],
    },
    Message {
        name: "ThpPairingRequest",
        wire_id: Some(1008),
        fields: &[
            Field {
                name: "host_name",
                tag: 1,
                ty: Ty::Str,
                repeated: false,
            },
            Field {
                name: "app_name",
                tag: 2,
                ty: Ty::Str,
                repeated: false,
            },
        ],
    },
    Message {
        name: "ThpPairingRequestApproved",
        wire_id: Some(1009),
        fields: &[],
    },
    Message {
        name: "ThpSelectMethod",
        wire_id: Some(1010),
        fields: &[Field {
            name: "selected_pairing_method",
            tag: 1,
            ty: Ty::Uint,
            repeated: false,
        }],
    },
    Message {
        name: "ThpPairingPreparationsFinished",
        wire_id: Some(1011),
        fields: &[],
    },
    Message {
        name: "ThpCredentialRequest",
        wire_id: Some(1016),
        fields: &[
            Field {
                name: "host_static_public_key",
                tag: 1,
                ty: Ty::Bytes,
                repeated: false,
            },
            Field {
                name: "autoconnect",
                tag: 2,
                ty: Ty::Bool,
                repeated: false,
            },
            Field {
                name: "credential",
                tag: 3,
                ty: Ty::Bytes,
                repeated: false,
            },
        ],
    },
    Message {
        name: "ThpCredentialResponse",
        wire_id: Some(1017),
        fields: &[
            Field {
                name: "trezor_static_public_key",
                tag: 1,
                ty: Ty::Bytes,
                repeated: false,
            },
            Field {
                name: "credential",
                tag: 2,
                ty: Ty::Bytes,
                repeated: false,
            },
        ],
    },
    Message {
        name: "ThpEndRequest",
        wire_id: Some(1018),
        fields: &[],
    },
    Message {
        name: "ThpEndResponse",
        wire_id: Some(1019),
        fields: &[],
    },
    Message {
        name: "ThpCodeEntryCommitment",
        wire_id: Some(1024),
        fields: &[Field {
            name: "commitment",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpCodeEntryChallenge",
        wire_id: Some(1025),
        fields: &[Field {
            name: "challenge",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpCodeEntryCpaceTrezor",
        wire_id: Some(1026),
        fields: &[Field {
            name: "cpace_trezor_public_key",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpCodeEntryCpaceHostTag",
        wire_id: Some(1027),
        fields: &[
            Field {
                name: "cpace_host_public_key",
                tag: 1,
                ty: Ty::Bytes,
                repeated: false,
            },
            Field {
                name: "tag",
                tag: 2,
                ty: Ty::Bytes,
                repeated: false,
            },
        ],
    },
    Message {
        name: "ThpCodeEntrySecret",
        wire_id: Some(1028),
        fields: &[Field {
            name: "secret",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpQrCodeTag",
        wire_id: Some(1032),
        fields: &[Field {
            name: "tag",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpQrCodeSecret",
        wire_id: Some(1033),
        fields: &[Field {
            name: "secret",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpNfcTagHost",
        wire_id: Some(1040),
        fields: &[Field {
            name: "tag",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    Message {
        name: "ThpNfcTagTrezor",
        wire_id: Some(1041),
        fields: &[Field {
            name: "tag",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
    // Not wire messages: the device's properties (the channel allocation's
    // answer and the handshake's prologue) and the host's handshake payload.
    Message {
        name: "ThpDeviceProperties",
        wire_id: None,
        fields: &[
            Field {
                name: "internal_model",
                tag: 1,
                ty: Ty::Str,
                repeated: false,
            },
            Field {
                name: "model_variant",
                tag: 2,
                ty: Ty::Uint,
                repeated: false,
            },
            Field {
                name: "protocol_version_major",
                tag: 3,
                ty: Ty::Uint,
                repeated: false,
            },
            Field {
                name: "protocol_version_minor",
                tag: 4,
                ty: Ty::Uint,
                repeated: false,
            },
            Field {
                name: "pairing_methods",
                tag: 5,
                ty: Ty::Uint,
                repeated: true,
            },
        ],
    },
    Message {
        name: "ThpHandshakeCompletionReqNoisePayload",
        wire_id: None,
        fields: &[Field {
            name: "host_pairing_credential",
            tag: 1,
            ty: Ty::Bytes,
            repeated: false,
        }],
    },
];

/// THP's message called `name`.
pub fn message(name: &str) -> Option<&'static Message> {
    MESSAGES.iter().find(|m| m.name == name)
}

/// THP's message of wire type `id`.
pub fn by_wire_id(id: u16) -> Option<&'static Message> {
    MESSAGES.iter().find(|m| m.wire_id == Some(id))
}

/// CRC-32 (ISO 3309, as zlib's) of `parts` in turn.
pub fn crc32(parts: &[&[u8]]) -> u32 {
    crate::drive::png::crc32(parts)
}

/// The packets of one THP message: header, `payload`, CRC, cut into
/// 64-byte packets (the last zero-padded).
pub fn packets(ctrl: u8, cid: u16, payload: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(payload.len() + 9);
    msg.push(ctrl);
    msg.extend_from_slice(&cid.to_be_bytes());
    msg.extend_from_slice(&((payload.len() + 4) as u16).to_be_bytes());
    msg.extend_from_slice(payload);
    let crc = crc32(&[&msg]);
    msg.extend_from_slice(&crc.to_be_bytes());
    let mut out = Vec::with_capacity(msg.len().div_ceil(61) * PACKET);
    let first = msg.len().min(PACKET);
    out.extend_from_slice(&msg[..first]);
    out.resize(PACKET, 0);
    for chunk in msg[first..].chunks(PACKET - 3) {
        out.push(ctrl::CONT);
        out.extend_from_slice(&cid.to_be_bytes());
        out.extend_from_slice(chunk);
        out.resize(out.len().next_multiple_of(PACKET), 0);
    }
    out
}

/// One THP message received whole: its `ctrl` byte, channel and payload
/// (CRC checked and removed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The control byte, as sent (sequence and ACK bits included).
    pub ctrl: u8,
    /// The channel id.
    pub cid: u16,
    /// The payload, without the CRC.
    pub payload: Vec<u8>,
}

/// Reassembles THP messages from packets.
#[derive(Clone, Debug, Default)]
pub struct Reassembly {
    pending: Vec<u8>,
    buf: Vec<u8>,
    need: usize,
    cid: u16,
    /// Messages dropped for a bad CRC, for the log.
    pub bad_crc: u32,
}

impl Reassembly {
    /// Feed bytes as the device sent them; every message completed.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(bytes);
        let mut done = Vec::new();
        while self.pending.len() >= PACKET {
            let p: Vec<u8> = self.pending.drain(..PACKET).collect();
            let cid = u16::from_be_bytes([p[1], p[2]]);
            if p[0] == ctrl::CONT {
                if self.need == 0 || cid != self.cid {
                    continue;
                }
                let take = (self.need - self.buf.len()).min(PACKET - 3);
                self.buf.extend_from_slice(&p[3..3 + take]);
            } else {
                // `?`: an old-protocol report, not ours.
                if p[0] == b'?' {
                    continue;
                }
                let len = usize::from(u16::from_be_bytes([p[3], p[4]]));
                self.need = 5 + len;
                self.cid = cid;
                self.buf.clear();
                self.buf.extend_from_slice(&p[..self.need.min(PACKET)]);
            }
            if self.need > 0 && self.buf.len() >= self.need {
                let n = self.need;
                self.need = 0;
                if n < 9 {
                    self.bad_crc += 1;
                    continue;
                }
                let crc = u32::from_be_bytes([
                    self.buf[n - 4],
                    self.buf[n - 3],
                    self.buf[n - 2],
                    self.buf[n - 1],
                ]);
                if crc32(&[&self.buf[..n - 4]]) != crc {
                    self.bad_crc += 1;
                    continue;
                }
                done.push(Frame {
                    ctrl: self.buf[0],
                    cid: self.cid,
                    payload: self.buf[5..n - 4].to_vec(),
                });
            }
        }
        done
    }

    /// Nothing half-received.
    pub fn is_idle(&self) -> bool {
        self.need == 0 && self.pending.is_empty()
    }
}

/// SHA-256 of `data`.
pub fn sha256_of(data: &[u8]) -> [u8; 32] {
    sha256(&[data])
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    let mut r = [0u8; 32];
    r.copy_from_slice(h.finalize().as_ref());
    r
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = HmacSha256::new(key);
    for p in parts {
        m.update(p);
    }
    let mut r = [0u8; 32];
    r.copy_from_slice(m.finalize().as_ref());
    r
}

/// Noise's `HKDF(ck, ikm, 2)` over HMAC-SHA-256, as the image's `_hkdf`.
pub fn hkdf(ck: &[u8], ikm: &[u8]) -> ([u8; 32], [u8; 32]) {
    let t = hmac(ck, &[ikm]);
    let a = hmac(&t, &[&[1]]);
    let b = hmac(&t, &[&a, &[2]]);
    (a, b)
}

fn iv(nonce: u64) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[4..].copy_from_slice(&nonce.to_be_bytes());
    iv
}

/// AES-256-GCM: `plain` encrypted, the tag appended.
pub fn seal(key: &[u8; 32], nonce: u64, aad: &[u8], plain: &[u8]) -> Vec<u8> {
    let g = Gcm::new(Aes256::new(key));
    let mut buf = plain.to_vec();
    let tag = g.encrypt(&iv(nonce), aad, &mut buf);
    buf.extend_from_slice(&tag);
    buf
}

/// AES-256-GCM: `sealed` (tag last) checked and decrypted.
pub fn open(key: &[u8; 32], nonce: u64, aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 16 {
        return None;
    }
    let (c, t) = sealed.split_at(sealed.len() - 16);
    let mut tag = [0u8; 16];
    tag.copy_from_slice(t);
    let mut buf = c.to_vec();
    Gcm::new(Aes256::new(key))
        .decrypt(&iv(nonce), aad, &mut buf, &tag)
        .ok()?;
    Some(buf)
}

/// A public key from a private one.
pub fn public(private: &[u8; 32]) -> [u8; 32] {
    x25519(private, &BASE_POINT)
}

/// The keys a finished handshake gives the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Host to device.
    pub send: [u8; 32],
    /// Device to host.
    pub recv: [u8; 32],
    /// The handshake hash (pairing binds to it).
    pub h: [u8; 32],
}

/// The host's half of the handshake.
#[derive(Clone, Debug)]
pub struct Handshake {
    e: [u8; 32],
    s: [u8; 32],
    h: [u8; 32],
    ck: [u8; 32],
    k: [u8; 32],
    /// The device's ephemeral key, once received.
    pub device_ephemeral: [u8; 32],
    /// The device's static key as it travels (masked).
    pub device_masked_static: [u8; 32],
}

impl Handshake {
    /// Start: `properties` is the encoded `ThpDeviceProperties` from the
    /// channel allocation (the prologue), `e` and `s` the host's ephemeral
    /// and static private keys. The init request's payload is returned
    /// too: the ephemeral public key and the "try to unlock" byte.
    pub fn start(properties: &[u8], e: [u8; 32], s: [u8; 32], unlock: bool) -> (Self, Vec<u8>) {
        let ep = public(&e);
        let flag = [u8::from(unlock)];
        let mut h = sha256(&[PROTOCOL_NAME, properties]);
        h = sha256(&[&h, &ep]);
        h = sha256(&[&h, &flag]);
        let mut req = ep.to_vec();
        req.push(flag[0]);
        (
            Handshake {
                e,
                s,
                h,
                ck: *PROTOCOL_NAME,
                k: [0; 32],
                device_ephemeral: [0; 32],
                device_masked_static: [0; 32],
            },
            req,
        )
    }

    /// The device's init response (its ephemeral key, its masked static
    /// key sealed, an empty payload sealed); the completion request's
    /// payload and the keys, or why the response does not check.
    pub fn respond(&mut self, res: &[u8], noise_payload: &[u8]) -> Result<(Vec<u8>, Keys), String> {
        if res.len() != 32 + 48 + 16 {
            return Err(format!("handshake init response of {} bytes", res.len()));
        }
        let mut te = [0u8; 32];
        te.copy_from_slice(&res[..32]);
        self.device_ephemeral = te;
        self.h = sha256(&[&self.h, &te]);
        (self.ck, self.k) = hkdf(&self.ck, &x25519(&self.e, &te));
        let enc_s = &res[32..80];
        let ms = open(&self.k, 0, &self.h, enc_s).ok_or("the device's static key does not open")?;
        self.device_masked_static.copy_from_slice(&ms);
        self.h = sha256(&[&self.h, enc_s]);
        (self.ck, self.k) = hkdf(&self.ck, &x25519(&self.e, &self.device_masked_static));
        let tag = &res[80..];
        open(&self.k, 0, &self.h, tag).ok_or("the device's handshake payload does not open")?;
        self.h = sha256(&[&self.h, tag]);
        // -> s, se
        let sp = public(&self.s);
        let enc_hs = seal(&self.k, 1, &self.h, &sp);
        self.h = sha256(&[&self.h, &enc_hs]);
        (self.ck, self.k) = hkdf(&self.ck, &x25519(&self.s, &te));
        let enc_p = seal(&self.k, 0, &self.h, noise_payload);
        self.h = sha256(&[&self.h, &enc_p]);
        let (send, recv) = hkdf(&self.ck, &[]);
        let mut out = enc_hs;
        out.extend_from_slice(&enc_p);
        Ok((
            out,
            Keys {
                send,
                recv,
                h: self.h,
            },
        ))
    }
}

/// The field of Curve25519, enough of it for Elligator 2.
mod fe {
    /// An element, fully reduced, little-endian limbs.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Fe(pub [u64; 4]);

    const P: [u64; 4] = [
        0xFFFF_FFFF_FFFF_FFED,
        u64::MAX,
        u64::MAX,
        0x7FFF_FFFF_FFFF_FFFF,
    ];

    fn geq_p(a: &[u64; 4]) -> bool {
        for i in (0..4).rev() {
            if a[i] != P[i] {
                return a[i] > P[i];
            }
        }
        true
    }

    fn sub_p(a: &mut [u64; 4]) {
        let mut borrow = 0u64;
        for (x, p) in a.iter_mut().zip(P) {
            let (d, b1) = x.overflowing_sub(p);
            let (d, b2) = d.overflowing_sub(borrow);
            *x = d;
            borrow = u64::from(b1 || b2);
        }
    }

    fn norm(mut a: [u64; 4]) -> Fe {
        while geq_p(&a) {
            sub_p(&mut a);
        }
        Fe(a)
    }

    impl Fe {
        pub const ZERO: Fe = Fe([0; 4]);
        pub const ONE: Fe = Fe([1, 0, 0, 0]);

        pub fn small(v: u64) -> Fe {
            Fe([v, 0, 0, 0])
        }

        /// From 32 bytes little-endian, the top bit cleared (RFC 7748
        /// §5's decoding of a u-coordinate).
        pub fn from_bytes(b: &[u8; 32]) -> Fe {
            let mut l = [0u64; 4];
            for (i, x) in l.iter_mut().enumerate() {
                let mut w = [0u8; 8];
                w.copy_from_slice(&b[8 * i..8 * i + 8]);
                *x = u64::from_le_bytes(w);
            }
            l[3] &= 0x7FFF_FFFF_FFFF_FFFF;
            norm(l)
        }

        pub fn to_bytes(self) -> [u8; 32] {
            let mut out = [0u8; 32];
            for (i, x) in self.0.iter().enumerate() {
                out[8 * i..8 * i + 8].copy_from_slice(&x.to_le_bytes());
            }
            out
        }

        pub fn add(self, o: Fe) -> Fe {
            let mut r = [0u64; 4];
            let mut c = 0u128;
            for (i, x) in r.iter_mut().enumerate() {
                let s = u128::from(self.0[i]) + u128::from(o.0[i]) + c;
                *x = s as u64;
                c = s >> 64;
            }
            // Both under p < 2^255: no carry out of 256 bits.
            norm(r)
        }

        pub fn neg(self) -> Fe {
            if self == Fe::ZERO {
                return self;
            }
            let mut r = P;
            let mut borrow = 0u64;
            for (x, s) in r.iter_mut().zip(self.0) {
                let (d, b1) = x.overflowing_sub(s);
                let (d, b2) = d.overflowing_sub(borrow);
                *x = d;
                borrow = u64::from(b1 || b2);
            }
            Fe(r)
        }

        pub fn sub(self, o: Fe) -> Fe {
            self.add(o.neg())
        }

        pub fn mul(self, o: Fe) -> Fe {
            let mut w = [0u128; 8];
            for i in 0..4 {
                let mut c = 0u128;
                for j in 0..4 {
                    let t = u128::from(self.0[i]) * u128::from(o.0[j]) + w[i + j] + c;
                    w[i + j] = t & 0xFFFF_FFFF_FFFF_FFFF;
                    c = t >> 64;
                }
                w[i + 4] += c;
            }
            // 2^256 = 38 (mod p).
            let mut r = [0u128; 5];
            let mut c = 0u128;
            for i in 0..4 {
                let t = w[i] + 38 * w[i + 4] + c;
                r[i] = t & 0xFFFF_FFFF_FFFF_FFFF;
                c = t >> 64;
            }
            r[4] = c;
            // Fold what is above 2^255: 2^255 = 19 (mod p).
            let top = (r[4] << 1) | (r[3] >> 63);
            r[3] &= 0x7FFF_FFFF_FFFF_FFFF;
            let mut c = top * 19;
            let mut out = [0u64; 4];
            for i in 0..4 {
                let t = r[i] + c;
                out[i] = t as u64;
                c = t >> 64;
            }
            norm(out)
        }

        pub fn pow(self, e: [u64; 4]) -> Fe {
            let mut r = Fe::ONE;
            for i in (0..256).rev() {
                r = r.mul(r);
                if (e[i / 64] >> (i % 64)) & 1 == 1 {
                    r = r.mul(self);
                }
            }
            r
        }

        /// The inverse (0 for 0, RFC 9380's `inv0`).
        pub fn inv0(self) -> Fe {
            self.pow([
                0xFFFF_FFFF_FFFF_FFEB,
                u64::MAX,
                u64::MAX,
                0x7FFF_FFFF_FFFF_FFFF,
            ])
        }

        /// Whether a square (0 included).
        pub fn is_square(self) -> bool {
            let l = self.pow([
                0xFFFF_FFFF_FFFF_FFF6,
                u64::MAX,
                u64::MAX,
                0x3FFF_FFFF_FFFF_FFFF,
            ]);
            l == Fe::ONE || l == Fe::ZERO
        }
    }
}

/// RFC 9380 §6.7.1 Elligator 2 onto Curve25519 (J = 486662, K = 1, Z = 2;
/// §6.7.1's straight-line steps), the u-coordinate of the point, from 32
/// bytes read as a u-coordinate (RFC 7748 §5).
pub fn elligator2(r: &[u8; 32]) -> [u8; 32] {
    use fe::Fe;
    let j = Fe::small(486_662);
    let u = Fe::from_bytes(r);
    let mut t1 = Fe::small(2).mul(u.mul(u));
    if t1 == Fe::ONE.neg() {
        t1 = Fe::ZERO;
    }
    let x1 = j.neg().mul(t1.add(Fe::ONE).inv0());
    let gx1 = x1.mul(x1.mul(x1.add(j)).add(Fe::ONE));
    let x2 = x1.neg().sub(j);
    let x = if gx1.is_square() { x1 } else { x2 };
    x.to_bytes()
}

/// CPace's generator for code `code` over handshake hash `h`, as the
/// image's `Cpace.generate_keys`: SHA-512 of the length-prefixed
/// "CPace255", the code, 111 zero bytes and `h`, and an empty session id;
/// its first 32 bytes through Elligator 2.
pub fn cpace_generator(code: &[u8], h: &[u8; 32]) -> [u8; 32] {
    let mut d = Sha512::new();
    d.update(b"\x08CPace255");
    d.update(&[code.len() as u8]);
    d.update(code);
    d.update(&[111]);
    d.update(&[0u8; 111]);
    d.update(&[32]);
    d.update(h);
    d.update(&[0]);
    let full = d.finalize();
    let mut g = [0u8; 32];
    g.copy_from_slice(&full.as_ref()[..32]);
    elligator2(&g)
}

/// The host's CPace answer: its public key and the tag (SHA-256 of the
/// shared point) for the device's public key `trezor`.
pub fn cpace_host(
    code: &[u8],
    h: &[u8; 32],
    private: &[u8; 32],
    trezor: &[u8; 32],
) -> ([u8; 32], [u8; 32]) {
    let g = cpace_generator(code, h);
    let pk = x25519(private, &g);
    let k = x25519(private, trezor);
    (pk, sha256(&[&k]))
}

/// The code the device shows, from what it reveals: SHA-256 of the method
/// (code entry, one byte), the handshake hash, its secret and the host's
/// challenge, big-endian, modulo a million.
pub fn code_entry_code(h: &[u8; 32], secret: &[u8], challenge: &[u8]) -> u32 {
    let d = sha256(&[&[PAIRING_CODE_ENTRY as u8], h, secret, challenge]);
    let mut r = 0u64;
    for b in d {
        r = (r * 256 + u64::from(b)) % 1_000_000;
    }
    r as u32
}

/// Where a channel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing sent yet.
    Idle,
    /// Allocation requested.
    Allocating,
    /// Handshake init sent.
    Init,
    /// Completion sent.
    Completion,
    /// Keys agreed: pairing or transport messages flow.
    Open,
    /// Given up (a transport error, or a check failed).
    Failed,
}

/// What the link has to tell the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A channel was allocated: its id and the device's properties.
    Allocated(u16, Vec<u8>),
    /// The handshake completed; the device's pairing state (0 unpaired,
    /// 1 paired, 2 paired and autoconnect).
    Handshake(u8),
    /// A message: session, wire type, protobuf.
    Message(u8, u16, Vec<u8>),
    /// A transport error from the device (1 busy, 2 unallocated channel,
    /// 3 decryption failed, 5 device locked).
    Error(u8),
    /// A line for the log.
    Note(String),
}

/// The host's end of one THP channel.
#[derive(Clone, Debug)]
pub struct Link {
    /// Where the channel is.
    pub state: State,
    /// The channel id (once allocated).
    pub cid: u16,
    /// The device's properties, encoded, as allocation gave them.
    pub properties: Vec<u8>,
    rx: Reassembly,
    tx: Vec<u8>,
    hs: Option<Handshake>,
    /// The agreed keys.
    pub keys: Option<Keys>,
    send_nonce: u64,
    recv_nonce: u64,
    /// The host's sequence bit for its next message.
    send_seq: u8,
    /// The sequence bit expected next from the device.
    recv_seq: u8,
    /// The last message sent and not yet acknowledged: its packets, and the
    /// time it went (for a retransmission).
    unacked: Option<(Vec<u8>, u64)>,
    alloc_nonce: [u8; 8],
    static_key: [u8; 32],
    rng_seed: [u8; 32],
    rng_n: u64,
    now_ns: u64,
    /// Ask the device to unlock itself during the handshake.
    pub unlock: bool,
    /// The noise payload of the completion request (a pairing credential).
    pub credential: Option<Vec<u8>>,
}

/// How long the host waits for an ACK before it sends a message again.
const RESEND_NS: u64 = 1_000_000_000;

impl Link {
    /// A link whose randomness (keys, nonces, challenges) comes from
    /// `seed`, so a run is the same every time. The host's static key is
    /// wltemu's own, from the same seed.
    pub fn new(seed: &[u8]) -> Link {
        let rng_seed = sha256(&[b"wltemu THP host", seed]);
        let static_key = sha256(&[b"wltemu THP host static key", seed]);
        Link {
            state: State::Idle,
            cid: 0,
            properties: Vec::new(),
            rx: Reassembly::default(),
            tx: Vec::new(),
            hs: None,
            keys: None,
            send_nonce: 0,
            recv_nonce: 1,
            send_seq: 0,
            recv_seq: 0,
            unacked: None,
            alloc_nonce: [0; 8],
            static_key,
            rng_seed,
            rng_n: 0,
            now_ns: 0,
            unlock: false,
            credential: None,
        }
    }

    /// 32 bytes of the host's (deterministic) randomness.
    pub fn random(&mut self) -> [u8; 32] {
        self.rng_n += 1;
        sha256(&[&self.rng_seed, &self.rng_n.to_be_bytes()])
    }

    /// The host's static public key.
    pub fn static_public(&self) -> [u8; 32] {
        public(&self.static_key)
    }

    /// The handshake hash, once the handshake is done.
    pub fn handshake_hash(&self) -> Option<[u8; 32]> {
        self.keys.as_ref().map(|k| k.h)
    }

    /// Request a channel.
    pub fn start(&mut self) {
        let r = self.random();
        self.alloc_nonce.copy_from_slice(&r[..8]);
        self.state = State::Allocating;
        self.tx
            .extend_from_slice(&packets(ctrl::ALLOC_REQ, BROADCAST, &self.alloc_nonce));
    }

    /// Whether a message can go now: the channel open, the last one
    /// acknowledged.
    pub fn can_send(&self) -> bool {
        self.state == State::Open && self.unacked.is_none()
    }

    /// Nothing in flight: no message unacknowledged or half received.
    pub fn is_idle(&self) -> bool {
        self.unacked.is_none() && self.rx.is_idle() && self.tx.is_empty()
    }

    fn send_tracked(&mut self, c: u8, payload: &[u8]) {
        let c = c | if self.send_seq == 1 { ctrl::SEQ } else { 0 };
        let p = packets(c, self.cid, payload);
        self.tx.extend_from_slice(&p);
        self.unacked = Some((p, self.now_ns));
    }

    /// Send message `id` on session `sid` (the channel open).
    pub fn send(&mut self, sid: u8, id: u16, payload: &[u8]) {
        let keys = self.keys.as_ref().expect("an open channel");
        let mut plain = Vec::with_capacity(payload.len() + 3);
        plain.push(sid);
        plain.extend_from_slice(&id.to_be_bytes());
        plain.extend_from_slice(payload);
        let sealed = seal(&keys.send, self.send_nonce, &[], &plain);
        self.send_nonce += 1;
        self.send_tracked(ctrl::ENCRYPTED, &sealed);
    }

    /// Packets waiting to go to the device.
    pub fn take_tx(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.tx)
    }

    /// Advance the link's clock; a message unacknowledged too long goes
    /// again.
    pub fn tick(&mut self, ns: u64) {
        self.now_ns += ns;
        if let Some((p, at)) = &mut self.unacked
            && self.now_ns - *at >= RESEND_NS
        {
            *at = self.now_ns;
            let p = p.clone();
            self.tx.extend_from_slice(&p);
        }
    }

    fn ack(&mut self, seq: u8) {
        let c = ctrl::ACK | if seq == 1 { ctrl::ACK_BIT } else { 0 };
        let p = packets(c, self.cid, &[]);
        self.tx.extend_from_slice(&p);
    }

    /// Feed bytes from the device; what happened.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut ev = Vec::new();
        let bad = self.rx.bad_crc;
        for fr in self.rx.feed(bytes) {
            self.frame(fr, &mut ev);
        }
        if self.rx.bad_crc != bad {
            ev.push(Event::Note(format!(
                "thp: {} packet(s) with a bad CRC dropped",
                self.rx.bad_crc - bad
            )));
        }
        ev
    }

    fn frame(&mut self, fr: Frame, ev: &mut Vec<Event>) {
        if fr.cid == BROADCAST {
            if fr.ctrl == ctrl::ALLOC_RES
                && self.state == State::Allocating
                && fr.payload.len() >= 10
                && fr.payload[..8] == self.alloc_nonce
            {
                self.cid = u16::from_be_bytes([fr.payload[8], fr.payload[9]]);
                self.properties = fr.payload[10..].to_vec();
                ev.push(Event::Allocated(self.cid, self.properties.clone()));
                let e = self.random();
                let (hs, req) = Handshake::start(&self.properties, e, self.static_key, self.unlock);
                self.hs = Some(hs);
                self.state = State::Init;
                self.send_tracked(ctrl::INIT_REQ, &req);
            }
            return;
        }
        if fr.cid != self.cid {
            ev.push(Event::Note(format!(
                "thp: ignored a message on channel {:04x}",
                fr.cid
            )));
            return;
        }
        let base = fr.ctrl & !(ctrl::SEQ | ctrl::ACK_BIT);
        if base == ctrl::ERROR {
            let code = fr.payload.first().copied().unwrap_or(0);
            self.state = State::Failed;
            self.unacked = None;
            ev.push(Event::Error(code));
            return;
        }
        if fr.ctrl & !ctrl::ACK_BIT == ctrl::ACK {
            let bit = u8::from(fr.ctrl & ctrl::ACK_BIT != 0);
            if self.unacked.is_some() && bit == self.send_seq {
                self.unacked = None;
                self.send_seq ^= 1;
            }
            return;
        }
        // A message: acknowledge it, drop it if it is one seen already.
        let seq = u8::from(fr.ctrl & ctrl::SEQ != 0);
        self.ack(seq);
        if seq != self.recv_seq {
            return;
        }
        self.recv_seq ^= 1;
        // A message implies the device has our last one.
        if fr.ctrl & ctrl::ACK_BIT != 0 && self.unacked.is_some() {
            self.unacked = None;
            self.send_seq ^= 1;
        }
        match (base, self.state) {
            (ctrl::INIT_RES, State::Init) => {
                let payload = self.credential_payload();
                let r = self
                    .hs
                    .as_mut()
                    .expect("a handshake")
                    .respond(&fr.payload, &payload);
                match r {
                    Ok((req, keys)) => {
                        self.keys = Some(keys);
                        self.state = State::Completion;
                        self.send_tracked(ctrl::COMP_REQ, &req);
                    }
                    Err(e) => {
                        self.state = State::Failed;
                        ev.push(Event::Note(format!("thp: {e}")));
                    }
                }
            }
            (ctrl::COMP_RES, State::Completion) => {
                let keys = self.keys.as_ref().expect("keys");
                match open(&keys.recv, 0, &[], &fr.payload) {
                    Some(p) if p.len() == 1 => {
                        self.hs = None;
                        self.state = State::Open;
                        ev.push(Event::Handshake(p[0]));
                    }
                    _ => {
                        self.state = State::Failed;
                        ev.push(Event::Note(
                            "thp: the handshake completion response does not open".into(),
                        ));
                    }
                }
            }
            (ctrl::ENCRYPTED, State::Open) => {
                let keys = self.keys.as_ref().expect("keys");
                match open(&keys.recv, self.recv_nonce, &[], &fr.payload) {
                    Some(p) if p.len() >= 3 => {
                        self.recv_nonce += 1;
                        ev.push(Event::Message(
                            p[0],
                            u16::from_be_bytes([p[1], p[2]]),
                            p[3..].to_vec(),
                        ));
                    }
                    _ => {
                        self.state = State::Failed;
                        ev.push(Event::Note(format!(
                            "thp: a transport message (nonce {}) does not open",
                            self.recv_nonce
                        )));
                    }
                }
            }
            (c, s) => ev.push(Event::Note(format!(
                "thp: unexpected ctrl {c:#04x} in state {s:?}"
            ))),
        }
    }

    /// The link as bytes, for a run state: only an idle, open (or never
    /// started) link can be kept; `None` otherwise.
    pub fn save(&self) -> Option<Vec<u8>> {
        if !self.is_idle() || !matches!(self.state, State::Open | State::Idle) {
            return None;
        }
        let mut w = Vec::new();
        let put = |w: &mut Vec<u8>, b: &[u8]| {
            w.extend_from_slice(&(b.len() as u32).to_le_bytes());
            w.extend_from_slice(b);
        };
        w.push(u8::from(self.state == State::Open));
        w.extend_from_slice(&self.cid.to_le_bytes());
        put(&mut w, &self.properties);
        match &self.keys {
            Some(k) => {
                w.push(1);
                w.extend_from_slice(&k.send);
                w.extend_from_slice(&k.recv);
                w.extend_from_slice(&k.h);
            }
            None => w.push(0),
        }
        for v in [self.send_nonce, self.recv_nonce, self.rng_n, self.now_ns] {
            w.extend_from_slice(&v.to_le_bytes());
        }
        w.extend_from_slice(&[self.send_seq, self.recv_seq, u8::from(self.unlock)]);
        w.extend_from_slice(&self.alloc_nonce);
        w.extend_from_slice(&self.static_key);
        w.extend_from_slice(&self.rng_seed);
        put(&mut w, self.credential.as_deref().unwrap_or(&[]));
        w.push(u8::from(self.credential.is_some()));
        Some(w)
    }

    /// A link from [`Link::save`]'s bytes.
    pub fn load(b: &[u8]) -> Option<Link> {
        struct Cur<'a>(&'a [u8], usize);
        impl<'a> Cur<'a> {
            fn take(&mut self, n: usize) -> Option<&'a [u8]> {
                let s = self.0.get(self.1..self.1 + n)?;
                self.1 += n;
                Some(s)
            }
            fn u8(&mut self) -> Option<u8> {
                Some(self.take(1)?[0])
            }
            fn u32(&mut self) -> Option<usize> {
                Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
            }
            fn u64(&mut self) -> Option<u64> {
                Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
            }
            fn arr(&mut self) -> Option<[u8; 32]> {
                self.take(32)?.try_into().ok()
            }
        }
        let mut c = Cur(b, 0);
        let mut l = Link::new(&[]);
        l.state = if c.u8()? == 1 {
            State::Open
        } else {
            State::Idle
        };
        l.cid = u16::from_le_bytes(c.take(2)?.try_into().ok()?);
        let n = c.u32()?;
        l.properties = c.take(n)?.to_vec();
        if c.u8()? == 1 {
            l.keys = Some(Keys {
                send: c.arr()?,
                recv: c.arr()?,
                h: c.arr()?,
            });
        }
        (l.send_nonce, l.recv_nonce, l.rng_n, l.now_ns) = (c.u64()?, c.u64()?, c.u64()?, c.u64()?);
        (l.send_seq, l.recv_seq, l.unlock) = (c.u8()?, c.u8()?, c.u8()? == 1);
        l.alloc_nonce = c.take(8)?.try_into().ok()?;
        l.static_key = c.arr()?;
        l.rng_seed = c.arr()?;
        let n = c.u32()?;
        let cred = c.take(n)?.to_vec();
        if c.u8()? == 1 {
            l.credential = Some(cred);
        }
        (c.1 == b.len()).then_some(l)
    }

    fn credential_payload(&self) -> Vec<u8> {
        // ThpHandshakeCompletionReqNoisePayload: field 1, bytes.
        let mut out = Vec::new();
        if let Some(c) = &self.credential {
            out.push(0x0A);
            let mut n = c.len();
            while n >= 0x80 {
                out.push((n as u8) | 0x80);
                n >>= 7;
            }
            out.push(n as u8);
            out.extend_from_slice(c);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The device's side of the handshake, as the image's
    /// `Handshake.handle_th1_crypto` / `handle_th2_crypto` do it.
    struct Device {
        s: [u8; 32],
        e: [u8; 32],
        h: [u8; 32],
        ck: [u8; 32],
        k: [u8; 32],
    }

    impl Device {
        fn th1(
            props: &[u8],
            host_e: &[u8; 32],
            flag: &[u8],
            s: [u8; 32],
            e: [u8; 32],
        ) -> (Self, Vec<u8>) {
            let sp = public(&s);
            let ep = public(&e);
            let mut h = sha256(&[PROTOCOL_NAME, props]);
            h = sha256(&[&h, host_e]);
            h = sha256(&[&h, flag]);
            h = sha256(&[&h, &ep]);
            let (ck, k) = hkdf(PROTOCOL_NAME, &x25519(&e, host_e));
            let mask = sha256(&[&sp, &ep]);
            let masked = x25519(&mask, &sp);
            let enc = seal(&k, 0, &h, &masked);
            h = sha256(&[&h, &enc]);
            let (ck, k) = hkdf(&ck, &x25519(&mask, &x25519(&s, host_e)));
            let tag = seal(&k, 0, &h, &[]);
            h = sha256(&[&h, &tag]);
            let mut out = ep.to_vec();
            out.extend_from_slice(&enc);
            out.extend_from_slice(&tag);
            (Device { s, e, h, ck, k }, out)
        }

        fn th2(&mut self, req: &[u8]) -> ([u8; 32], [u8; 32], Vec<u8>) {
            let (enc_s, enc_p) = req.split_at(48);
            let hs = open(&self.k, 1, &self.h, enc_s).unwrap();
            self.h = sha256(&[&self.h, enc_s]);
            let mut hsk = [0u8; 32];
            hsk.copy_from_slice(&hs);
            (self.ck, self.k) = hkdf(&self.ck, &x25519(&self.e, &hsk));
            let p = open(&self.k, 0, &self.h, enc_p).unwrap();
            self.h = sha256(&[&self.h, enc_p]);
            let _ = self.s;
            let (rx, tx) = hkdf(&self.ck, &[]);
            (rx, tx, p)
        }
    }

    #[test]
    fn the_handshake_agrees_with_the_devices_side() {
        let props = b"\x0a\x04T3W1\x18\x02\x20\x01\x28\x02";
        let (mut hs, req) = Handshake::start(props, [7; 32], [9; 32], false);
        assert_eq!(req.len(), 33);
        let mut he = [0u8; 32];
        he.copy_from_slice(&req[..32]);
        let (mut dev, res) = Device::th1(props, &he, &req[32..], [3; 32], [5; 32]);
        let (comp, keys) = hs.respond(&res, b"").unwrap();
        let (rx, tx, p) = dev.th2(&comp);
        assert!(p.is_empty());
        assert_eq!((keys.send, keys.recv, keys.h), (rx, tx, dev.h));
    }

    #[test]
    fn a_link_saves_and_loads() {
        let mut l = Link::new(b"x");
        l.state = State::Open;
        l.cid = 0x1234;
        l.properties = alloc::vec![1, 2, 3];
        l.keys = Some(Keys {
            send: [1; 32],
            recv: [2; 32],
            h: [3; 32],
        });
        l.send_nonce = 5;
        l.recv_seq = 1;
        l.credential = Some(alloc::vec![9; 40]);
        let b = l.save().unwrap();
        let m = Link::load(&b).unwrap();
        assert_eq!(m.save().unwrap(), b);
        assert_eq!((m.cid, m.send_nonce, m.recv_seq), (0x1234, 5, 1));
    }

    #[test]
    fn packets_round_trip() {
        let payload: Vec<u8> = (0..150u8).collect();
        let p = packets(0x14, 0x1234, &payload);
        assert_eq!(p.len(), 3 * 64);
        assert_eq!(&p[..5], &[0x14, 0x12, 0x34, 0, 154]);
        assert_eq!(&p[64..67], &[0x80, 0x12, 0x34]);
        let mut r = Reassembly::default();
        let got = r.feed(&p);
        assert_eq!(
            got,
            alloc::vec![Frame {
                ctrl: 0x14,
                cid: 0x1234,
                payload
            }]
        );
    }

    #[test]
    fn the_field_inverts_and_squares() {
        use fe::Fe;
        let a = Fe::small(123_456_789);
        assert_eq!(a.mul(a.inv0()), Fe::ONE);
        assert!(Fe::small(4).is_square());
        // 2 is not a square mod 2^255 - 19 (p = 5 mod 8).
        assert!(!Fe::small(2).is_square());
        assert_eq!(Fe::small(5).sub(Fe::small(7)).add(Fe::small(2)), Fe::ZERO);
    }

    #[test]
    fn elligator2_lands_on_the_curve() {
        // v^2 = u^3 + J u^2 + u must be a square for the u returned.
        use fe::Fe;
        for seed in 0u8..8 {
            let u = Fe::from_bytes(&elligator2(&[seed.wrapping_mul(37); 32]));
            let j = Fe::small(486_662);
            let g = u.mul(u.mul(u.add(j)).add(Fe::ONE));
            assert!(g.is_square(), "seed {seed}");
        }
    }

    #[test]
    fn cpace_agrees_with_the_devices_side() {
        let h = [0x42; 32];
        let code = b"123456";
        // The device: a private key on the generator.
        let tp = [0x11; 32];
        let t_pub = x25519(&tp, &cpace_generator(code, &h));
        let (y_pub, tag) = cpace_host(code, &h, &[0x22; 32], &t_pub);
        assert_eq!(sha256(&[&x25519(&tp, &y_pub)]), tag);
    }
}
