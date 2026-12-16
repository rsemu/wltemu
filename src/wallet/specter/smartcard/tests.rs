//! The card from the reader's side: Specter's `securechannel.py` and
//! `secureapplet.py` (MIT) played against the model, and the T=1 framing
//! its `uscard` module speaks.

use super::*;
use purecrypto::ec::secp256k1_ecdsa::{Secp256k1EcdsaPublicKey, Secp256k1EcdsaSignature};

/// The host's side of an open channel.
struct Host {
    card_pub: Vec<u8>,
    host_aes: [u8; 32],
    card_aes: [u8; 32],
    host_mac: [u8; 32],
    card_mac: [u8; 32],
    iv: u128,
}

fn sw(r: &[u8]) -> u16 {
    u16::from_be_bytes([r[r.len() - 2], r[r.len() - 1]])
}

fn apdu(head: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut a = head.to_vec();
    a.push(data.len() as u8);
    a.extend_from_slice(data);
    a
}

/// A DER signature's (r, s), as 64 bytes.
fn der_to_raw(der: &[u8]) -> [u8; 64] {
    assert_eq!(der[0], 0x30);
    let mut out = [0u8; 64];
    let mut at = 2;
    for half in 0..2 {
        assert_eq!(der[at], 0x02);
        let len = usize::from(der[at + 1]);
        let v = &der[at + 2..at + 2 + len];
        let v = if v.len() == 33 { &v[1..] } else { v };
        out[half * 32 + 32 - v.len()..half * 32 + 32].copy_from_slice(v);
        at += 2 + len;
    }
    out
}

/// `SecureChannel.open("es")`, as Specter's host does it.
fn open_es(card: &mut Applet, host_secret: &[u8; 32]) -> Host {
    let r = card.apdu(&[0xB0, 0xB2, 0, 0]);
    assert_eq!(sw(&r), SW_OK);
    let card_pub = r[..r.len() - 2].to_vec();
    assert_eq!(card_pub.len(), 65);
    let host_pub = public_key(host_secret).unwrap();
    let shared = ecdh(host_secret, &card_pub).unwrap();
    let r = card.apdu(&apdu([0xB0, 0xB4, 0, 0], &host_pub));
    assert_eq!(sw(&r), SW_OK, "{r:02x?}");
    let body = &r[..r.len() - 2];
    let (nonce, rest) = body.split_at(32);
    let (tag, sig) = rest.split_at(MAC_LEN);
    let secret = sha(&[&shared, nonce]);
    let ch = Channel::open(&secret);
    assert_eq!(&hmac(&ch.card_mac, &[nonce])[..MAC_LEN], tag);
    let key = Secp256k1EcdsaPublicKey::from_sec1(&card_pub).unwrap();
    let sig = Secp256k1EcdsaSignature::from_bytes(&der_to_raw(sig));
    key.verify::<Sha256>(&body[..32 + MAC_LEN], &sig)
        .expect("the card signs the channel's opening");
    Host {
        card_pub,
        host_aes: ch.host_aes,
        card_aes: ch.card_aes,
        host_mac: ch.host_mac,
        card_mac: ch.card_mac,
        iv: 0,
    }
}

impl Host {
    /// `SecureChannel.request`: the plaintext answer, its code first.
    fn request(&mut self, card: &mut Applet, data: &[u8]) -> Vec<u8> {
        let iv = self.iv.to_be_bytes();
        let mut ct = pad(data);
        Cbc::new(Aes256::new(&self.host_aes), &iv)
            .encrypt(&mut ct)
            .unwrap();
        let mac = hmac(&self.host_mac, &[&iv, &ct]);
        ct.extend_from_slice(&mac[..MAC_LEN]);
        let r = card.apdu(&apdu([0xB0, 0xB6, 0, 0], &ct));
        assert_eq!(sw(&r), SW_OK, "{r:02x?}");
        let res = &r[..r.len() - 2];
        let (body, tag) = res.split_at(res.len() - MAC_LEN);
        assert_eq!(&hmac(&self.card_mac, &[&iv, body])[..MAC_LEN], tag);
        let mut plain = body.to_vec();
        Cbc::new(Aes256::new(&self.card_aes), &iv)
            .decrypt(&mut plain)
            .unwrap();
        self.iv += 1;
        unpad(&plain).unwrap().to_vec()
    }
}

fn selected(seed: u64) -> Applet {
    let mut card = Applet::new(seed);
    assert_eq!(sw(&card.apdu(&[0x00, 0xB2, 0, 0])), SW_CLA_NOT_SUPPORTED);
    assert_eq!(
        card.apdu(&apdu([0x00, 0xA4, 0x04, 0x00], &AID)),
        [0x90, 0x00]
    );
    card
}

#[test]
fn the_memorycard_session_specter_runs() {
    let mut card = selected(1);
    let mut host = open_es(&mut card, &[0x42; 32]);
    // Echo, then the PIN: none set, set it (SHA-256 of "1234", as Specter
    // sends it), unlocked.
    assert_eq!(host.request(&mut card, b"\x00\x00ping"), b"\x90\x00ping");
    assert_eq!(
        host.request(&mut card, b"\x03\x00"),
        [0x90, 0x00, 10, 10, 0]
    );
    let pin = sha256(b"1234");
    let mut set = b"\x03\x04".to_vec();
    set.extend_from_slice(&pin);
    assert_eq!(host.request(&mut card, &set), [0x90, 0x00]);
    assert_eq!(
        host.request(&mut card, b"\x03\x00"),
        [0x90, 0x00, 10, 10, 2]
    );
    // Store a secret and read it back.
    let mut put = b"\x05\x01".to_vec();
    put.extend_from_slice(b"an encrypted blob");
    let mut want = b"\x90\x00".to_vec();
    want.extend_from_slice(b"an encrypted blob");
    assert_eq!(host.request(&mut card, &put), want);
    assert_eq!(host.request(&mut card, b"\x05\x00"), want);

    // A power cycle: the card's RAM goes, its EEPROM stays. Locked until
    // the PIN, and a wrong PIN counts.
    card.reset();
    assert_eq!(
        card.apdu(&apdu([0x00, 0xA4, 0x04, 0x00], &AID)),
        [0x90, 0x00]
    );
    let mut host = open_es(&mut card, &[0x43; 32]);
    assert_eq!(
        host.request(&mut card, b"\x03\x00"),
        [0x90, 0x00, 10, 10, 1]
    );
    assert_eq!(host.request(&mut card, b"\x05\x00"), [0x05, 0x01]);
    let mut bad = b"\x03\x01".to_vec();
    bad.extend_from_slice(&sha256(b"4321"));
    assert_eq!(host.request(&mut card, &bad), [0x05, 0x02]);
    assert_eq!(host.request(&mut card, b"\x03\x00"), [0x90, 0x00, 9, 10, 1]);
    let mut good = b"\x03\x01".to_vec();
    good.extend_from_slice(&pin);
    assert_eq!(host.request(&mut card, &good), [0x90, 0x00]);
    assert_eq!(
        host.request(&mut card, b"\x03\x00"),
        [0x90, 0x00, 10, 10, 2]
    );
    assert_eq!(host.request(&mut card, b"\x05\x00"), want);
    // A tampered message closes the channel.
    let r = card.apdu(&apdu([0xB0, 0xB6, 0, 0], &[0u8; 30]));
    assert_eq!(sw(&r), SW_DATA_INVALID);
    assert!(card.channel.is_none() && !card.validated);
    assert_eq!(host.card_pub.len(), 65);
}

#[test]
fn ten_wrong_pins_block_the_card() {
    let mut card = selected(2);
    let mut host = open_es(&mut card, &[7; 32]);
    let mut set = b"\x03\x04".to_vec();
    set.extend_from_slice(&[1; 32]);
    assert_eq!(host.request(&mut card, &set), [0x90, 0x00]);
    assert_eq!(host.request(&mut card, b"\x03\x02"), [0x90, 0x00]);
    for left in (0..10).rev() {
        let mut bad = b"\x03\x01".to_vec();
        bad.extend_from_slice(&[2; 32]);
        assert_eq!(host.request(&mut card, &bad), [0x05, 0x02]);
        let status = if left == 0 { 3 } else { 1 };
        assert_eq!(
            host.request(&mut card, b"\x03\x00"),
            [0x90, 0x00, left, 10, status]
        );
    }
    let mut good = b"\x03\x01".to_vec();
    good.extend_from_slice(&[1; 32]);
    assert_eq!(host.request(&mut card, &good), [0x05, 0x03]);
}

/// What Specter's `uscard` sends after the ATR: a PPS for T=1, an IFS
/// request for 254 bytes, then a SELECT in an I-block; the card answers
/// each, and a long answer comes back chained in IFSD-sized blocks.
#[test]
fn t1_from_the_atr_to_a_chained_answer() {
    let mut s = State {
        applet: Applet::new(3),
        inserted: true,
        ..State::default()
    };
    s.pins(true, false);
    assert!(s.tx.is_empty(), "held in reset");
    s.pins(true, true);
    let atr_bytes: Vec<u8> = s.tx.drain(..).collect();
    assert_eq!(atr_bytes, atr());
    assert_eq!(atr_bytes.iter().skip(1).fold(0, |a, b| a ^ b), 0);
    let io = |s: &mut State, bytes: &[u8]| -> Vec<u8> {
        s.t1.input(bytes, &mut s.applet, &mut s.tx);
        s.tx.drain(..).collect()
    };
    assert_eq!(io(&mut s, &[0xFF, 0x01, 0xFE]), [0xFF, 0x01, 0xFE]);
    let ifs = block(0xC1, &[0xFE]);
    assert_eq!(io(&mut s, &ifs), block(0xE1, &[0xFE]));
    let select = apdu([0x00, 0xA4, 0x04, 0x00], &AID);
    assert_eq!(
        io(&mut s, &block(0x00, &select)),
        block(0x00, &[0x90, 0x00])
    );
    // A bad LRC: an R-block with an EDC error, N(R) the expected (1).
    let mut bad = block(0x40, &[0xB0, 0xB2, 0, 0]);
    *bad.last_mut().unwrap() ^= 1;
    assert_eq!(io(&mut s, &bad), block(0x91, &[]));
    // GET_PUBKEY (67 bytes back) with the reader's IFSD at 32: chained.
    let ifs = block(0xC1, &[32]);
    assert_eq!(io(&mut s, &ifs), block(0xE1, &[32]));
    let first = io(&mut s, &block(0x40, &[0xB0, 0xB2, 0, 0]));
    assert_eq!(first[1], 0x40 | 0x20, "N(S) 1, more");
    assert_eq!(first[2], 32);
    let second = io(&mut s, &block(0x80, &[]));
    assert_eq!(second[1], 0x20, "N(S) 0, more");
    let third = io(&mut s, &block(0x90, &[]));
    assert_eq!(third[1], 0x40, "N(S) 1, last");
    let mut answer = first[3..35].to_vec();
    answer.extend_from_slice(&second[3..35]);
    answer.extend_from_slice(&third[3..3 + usize::from(third[2])]);
    assert_eq!(answer.len(), 67);
    assert_eq!(&answer[65..], [0x90, 0x00]);
    assert_eq!(answer[..65], public_key(&s.applet.eeprom.key).unwrap());
    // A chained command: the card acknowledges the first part.
    let ack = io(&mut s, &block(0x20, &[0x00, 0xA4]));
    assert_eq!(ack, block(0x90, &[]));
    let tail = io(
        &mut s,
        &block(0x40, &[0x04, 0x00, 6, 0xB0, 0x0B, 0x51, 0x11, 0xCB, 0x01]),
    );
    assert_eq!(tail, block(0x00, &[0x90, 0x00]));
    // Power off: the line goes quiet, the card forgets its session.
    s.pins(false, true);
    assert_eq!(io(&mut s, &block(0x00, &select)), Vec::<u8>::new());
    assert!(!s.applet.selected);
}

/// A card pulled out while running stops (its RAM gone, nothing more to
/// send); pushed back in while the reader holds it powered and out of reset,
/// it answers to reset again. What it stored stays.
#[test]
fn a_card_pulled_out_and_pushed_back_in() {
    let mut s = State {
        applet: Applet::new(5),
        inserted: true,
        ..State::default()
    };
    s.pins(true, true);
    assert_eq!(s.tx.drain(..).collect::<Vec<u8>>(), atr());
    s.applet.eeprom.data = vec![1, 2, 3];
    s.tx.push_back(0x42);
    s.plug(false);
    assert!(!s.running() && s.tx.is_empty(), "stopped, nothing pending");
    s.plug(false);
    assert!(s.tx.is_empty(), "no edge: nothing happens");
    s.plug(true);
    assert_eq!(s.tx.drain(..).collect::<Vec<u8>>(), atr(), "an ATR at once");
    assert_eq!(s.applet.eeprom.data, [1, 2, 3], "its EEPROM kept");
    // Pulled out while unpowered: no ATR when it goes back in.
    s.pins(false, true);
    s.plug(false);
    s.plug(true);
    assert!(s.tx.is_empty());
}
