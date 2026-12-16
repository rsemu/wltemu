// What the page offers for a model, from the catalog alone: which host
// panel speaks its USB protocol, which lens it has, whether it has a microSD
// slot, NFC, a battery, a smartcard slot, and what cannot be done here (and
// why). App.vue picks its panels from this, the e2e tests check it per
// family, and web/README.md's "what each wallet needs" table says the same.
//
// The chips are the catalog's (src/catalog.rs); where a chip is listed but
// the board does not model it, the reason is a `note` the page shows.

const chips = (m) => [...(m.other ?? []), ...(m.secure ?? [])];
const has = (m, re) => chips(m).some((c) => re.test(c.part) || re.test(c.role));

/** The host panel for the model's USB protocol, or null (an air-gapped wallet). */
export function hostOf(m) {
  if (!m) return null;
  if (m.id === "trezor-t3w1") return "thp";
  switch (m.vendor) {
    case "satoshilabs":
    case "onekey":
      return "trezor";
    case "bitbox":
      return "bitbox";
    case "keepkey":
      return "keepkey";
    case "blockstream":
      return "jade";
    case "lnbits":
      return "lnbits";
    case "coinkite":
      return "ckcc";
    default:
      return null;
  }
}

/**
 * The lens: "scanner" (a module that hands the firmware decoded text: the
 * Specter's GM65, the Coldcard Q's), "camera" (an image sensor the firmware
 * reads frames from), or null.
 */
export function lensOf(m) {
  if (!m) return null;
  if (has(m, /scanner|barcode|GM65/i)) return "scanner";
  if (has(m, /camera/i)) return "camera";
  return null;
}

// Lenses, slots and parts the catalog lists that the board does not model:
// the panel says so instead of offering what cannot work.
const UNMODELLED = {
  "onekey-pro": { lens: "the OneKey Pro's camera (GC2145 on the DCMI) is not modelled: no QR codes in" },
  "trezor-t2t1": { card: "the Model T's microSD socket (SD protect) is not modelled" },
  "trezor-t3t1": { card: "the Safe 5's microSD socket is unconfirmed (its firmware handles the SD interrupt) and not modelled: no SD protect" },
  "bitbox02-nova": { card: "the BitBox02 Nova's microSD socket is not modelled (backups as recovery words only)" },
  seedsigner: { card: "SeedSigner's microSD card is the SeedSigner OS image it boots from: the firmware panel loads it" },
};

/** The model's microSD slot: true, false, or a string (listed, not usable here: why). */
export function cardOf(m) {
  if (!m || !has(m, /microSD/i)) return false;
  return UNMODELLED[m.id]?.card ?? true;
}

/** What the page offers for `m`. */
export function capabilities(m) {
  if (!m) return null;
  const lens = lensOf(m);
  return {
    host: hostOf(m),
    lens,
    lensNote: lens ? (UNMODELLED[m.id]?.lens ?? null) : null,
    card: cardOf(m),
    nfc: has(m, /\bNFC\b/),
    battery: m.vendor === "coinkite" && has(m, /battery/i),
    smartcard: has(m, /smartcard/i),
    notes: NOTES[m.id] ?? [],
  };
}

// What a person cannot do on the page with this model, or must know to get
// it set up, and why: shown in the board panel. Each is the wallet's doc's
// (docs/wallets/*.md), named in brackets.
const COLDCARD = "A blank Coldcard starts factory-fresh: its self-test wants the card taken out and put back (microSD card panel), every key, then \"Ship W/O Bag\" on the Factory Menu (coldcard.md, A unit starts factory-fresh).";
const KRUX = "No microSD: the boards' TF slot is not modelled; everything goes by the camera (krux.md).";
const JADE = "Jade: set up on the device via Options → Temporary Signer; a PIN needs Blockstream's PIN server, which is not modelled (jade.md).";
const BITBOX = "Set up from the BitBox02 panel: pair, confirm the code on the device, then create or restore; the password's two-finger confirm is the panel's (bitbox02.md).";
const TREZOR = "Set up from the Trezor panel: Initialize, then new wallet (ResetDevice) or the any-message form; confirm on the device (trezor.md).";
const TREZOR_BOOT = "Open a listed version: it boots on the bootloader its manifest names (bootloader auto); a release uploaded alone boots directly, and from 2.6 stops on \"Invalid bootloader header\".";
const ONEKEY_CLASSIC = "Set up on the device (Create New Wallet, the word quiz, the PIN); the Trezor panel is for addresses and signing (onekey.md).";
const ONEKEY_FACTORY = "A blank board starts in its factory tests: pass them on the screen, then the Trezor panel's \"onekey factory\" gives it a serial and certificate minted here and reboots it (onekey.md).";
const PASSPORT = "Passport 2.0–2.3: Foundation's online Security Check cannot be passed; use 2.4.0 or later. Choose Manual Setup, not Envoy (passport.md).";
const SPECTER = "First boot sets read protection and asks for a power cycle: replug. USB host commands need USB turned on in the device's settings; QR codes go in through the scanner row (specter.md).";
export const NOTES = {
  "coldcard-mk2": ["Coldcard Mk2: needs a Mk2 bootloader, which nobody publishes; every release carries the Mk3's, which stops on the Mk2's ATECC508A (coldcard.md, Mk2)."],
  "coldcard-mk3": [COLDCARD],
  "coldcard-mk4": [COLDCARD, "The Mk4 self-test wants an NFC tap (nfc tap). Open a -factory image: plain releases carry no bootloader."],
  "coldcard-mk5": [COLDCARD, "The self-test wants an NFC tap (nfc tap). Open a -factory image: plain releases carry no bootloader."],
  "coldcard-q1": [COLDCARD, "The Q's self-test wants its USB power pulled and plugged (pull usb power), an NFC tap, both card slots, and the bag's barcode scanned (QR scanner: any digits). It runs about 5× slower than the device (coldcard.md)."],
  "trezor-t1b1": [TREZOR, "Confirm with both buttons (both)."],
  "trezor-t2t1": [TREZOR, TREZOR_BOOT, "Drag on the screen to swipe; hold to confirm. SD protect is not available: the microSD socket is not modelled."],
  "trezor-t2b1": [TREZOR, TREZOR_BOOT, "Both buttons pick the middle choice (both); hold right to confirm. 2.9.0 needs a replug after its first boot."],
  "trezor-t3b1": [TREZOR, TREZOR_BOOT, "Both buttons pick the middle choice (both); hold right to confirm. 2.9.0 needs a replug after its first boot."],
  "trezor-t3t1": [TREZOR, TREZOR_BOOT, "Hold on the screen to confirm (about 3 s). 2.9.0 needs a replug after its first boot."],
  "trezor-t3w1": ["Open a listed version: it boots on the bootloader it carries (made in the page); a release uploaded alone boots directly and draws nothing.", "The Safe 7 speaks only THP: start the Trezor panel's session with THP, pair, and type the six digits the device shows. No Bluetooth host; the TROPIC01 firmware update is not modelled (trezor.md, Safe 7)."],
  "onekey-classic": [ONEKEY_CLASSIC, "Classic 2.x releases stop at \"Unknown bootloader detected\": use 3.x on the stock bootloader."],
  "onekey-classic1s": [ONEKEY_CLASSIC, "Its secure element is a protocol-level stand-in; Bluetooth answers its version only."],
  "onekey-classic1s-pure": [ONEKEY_CLASSIC, "Its secure element is a protocol-level stand-in."],
  "onekey-touch": [ONEKEY_FACTORY, "Needs OneKey's resource package (resources auto, or a file)."],
  "onekey-pro": [ONEKEY_FACTORY, "The camera, fingerprint sensor and NFC are not modelled (the factory tests of them pass by a stand-in)."],
  "passport-founders": [PASSPORT],
  "passport-batch2": [PASSPORT, "Batch 2 v2.0.1–2.0.3 draw nothing (rsemu#294)."],
  "krux-m5stickv": [KRUX],
  "krux-amigo": [KRUX],
  "krux-dock": [KRUX, "Krux 23.09.x misses encoder turns (debounce)."],
  "krux-cube": [KRUX],
  "krux-yahboom": [KRUX],
  "krux-wonder-mv": [KRUX],
  "krux-wonder-k": [KRUX, "Every tap after the first reads as a swipe (rsemu#304)."],
  "krux-tzt": [KRUX],
  "krux-embed-fire": [KRUX, "The OV2640 camera variant waits on rsemu#306."],
  seedsigner: ["SeedSigner has no host link; QR codes go in by the camera. It takes minutes to reach Home in the page (rsemu#285): the local server is the practical way (seedsigner.md)."],
  "bitbox02": [BITBOX],
  "bitbox02-optiga": [BITBOX],
  "bitbox02-nova": [BITBOX, "No Bluetooth host: the DA14531 is a stand-in."],
  "specter-diy": [SPECTER],
  "specter-shield": [SPECTER, "The smartcard keeps the PIN and key: insert or pull it on this panel."],
  "specter-shield-lite": [SPECTER, "The smartcard keeps the PIN and key: insert or pull it on this panel."],
  "keepkey-k1-14": ["Set up from the KeepKey panel (Initialize, new wallet or recovery); confirm by holding the button (hold button). Open a listed version: it boots on KeepKey's boot code (keepkey.md)."],
  "jade-v1": [JADE, "The v1 camera sees black (rsemu#290)."],
  "jade-v1-1": [JADE, "The v1 camera sees black (rsemu#290)."],
  "jade-plus": [JADE, "Its USB link works on 1.0.32, 1.0.33 and 1.0.42 (rsemu#321)."],
  "jade-core": [JADE, "No camera. Its USB link works on 1.0.42 (rsemu#321)."],
  "lnbits-tdisplay": ["Everything goes through the LNbits panel: accept the hash on the device, pair within 10 s, then create or restore. 0.8.0 cannot sign (no chunked PSBT) (lnbits.md)."],
  cardware: ["Cardware: signing goes by the camera, and no frame reaches the firmware whole yet (rsemu#313, rsemu#314): restore works, signing does not. After the PIN it asks to be unplugged: replug (cardware.md)."],
};
