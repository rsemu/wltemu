# Specter DIY with the Specter Shield: the key stored on the smartcard,
# encrypted, and loaded from it after a power cycle.
#
# With a card in the Shield's slot the firmware keeps its secrets on it
# (its `MemoryCard` keystore): at power-on it powers the card through the
# ST8034 (CMDVCCN, RSTIN), takes its ATR, negotiates T=1, selects the
# MemoryCard applet and opens its secure channel (secp256k1 ECDH, AES-256,
# HMAC); the PIN is set on the card, and the anti-phishing words come from
# the card's key. The card is wltemu's APDU-level stand-in for Specter's
# JavaCard applet, its key minted under the machine seed
# (docs/wallets/specter.md, *Specter Shield*).
#
# Then "abandon x11 about" typed in (abandon.inc), Settings, "Smartcard
# storage", "Save key to the card", "Encrypt": the entropy, encrypted with a
# key only this device holds, goes to the card ("Saving secret to the
# card...", read back, "Your key is stored on the smartcard now"). A power
# cycle: the device has no key, the card keeps the secret and the PIN, the
# same anti-phishing words come back; the PIN, "Load key from smartcard"
# ("Loading secret to the card..."), "Key is loaded!". The phrase shown
# again (Settings, "Show recovery phrase", the PIN again) is read off the
# screen and checked against the vector's master fingerprint, 73c5da0a.
#
# About 210 s of virtual time.

model   specter-shield
image   fw:1.10.5
font    specter-diy.glyphs

wait    screen == 438b9ea39f0cdc03 within 5s     # "Read protection is now: Level 1"
replug
# "Choose your PIN code using smartcard", the card's first word, "receive".
wait    screen == 027d0577910527ef within 200s
png     choose-pin.png

keytime 200ms 800ms
env     PIN 1234
repeat 4
  char D $PIN $N
  tap-match $D region 0 220 160 120 region 160 220 160 120 region 320 220 160 120 region 0 340 160 120 region 160 340 160 120 region 320 340 160 120 region 0 460 160 120 region 160 460 160 120 region 320 460 160 120 region 160 580 160 120
end
touch   240 735                                   # Next
settle  500ms within 20s
png     confirm-pin.png
repeat 4
  char D $PIN $N
  tap-match $D region 0 220 160 120 region 160 220 160 120 region 320 220 160 120 region 0 340 160 120 region 160 340 160 120 region 320 340 160 120 region 0 460 160 120 region 160 460 160 120 region 320 460 160 120 region 160 580 160 120
end
touch   240 735                                   # Next
# "Processing... Setting up PIN code...": the PIN goes to the card.
wait    region 45 205 390 20 == 48a9f13a9ede839c within 20s
wait    region 45 205 390 20 != 48a9f13a9ede839c within 300s
settle  2s within 60s
png     menu.png
checkpoint card-pin

# -- a key, then onto the card ---------------------------------------------------
include abandon.inc
touch   240 739                                   # Settings
settle  1s within 30s
png     settings.png                              # ..., "Smartcard storage", ...
touch   240 287                                   # Smartcard storage
settle  1s within 30s
png     storage.png                               # "Card fingerprint: ..."
touch   240 157                                   # Save key to the card
settle  1s within 30s
png     encrypt-prompt.png                        # "Encrypt the secret?"
touch   125 734                                   # Encrypt
wait    region 45 205 390 20 == 48a9f13a9ede839c within 20s   # "Saving secret to the card..."
wait    region 45 205 390 20 != 48a9f13a9ede839c within 120s
settle  2s within 60s
png     stored.png                                # "Your key is stored on the smartcard now."
touch   240 734                                   # OK
settle  1s within 30s
checkpoint stored

# -- a power cycle: the key is on the card only ------------------------------------
replug
# The bootloader's check and the firmware's start, then "Enter your PIN
# code" with the same words: the card kept its key.
run     20s
settle  2s within 120s
png     enter-pin.png
repeat 4
  char D $PIN $N
  tap-match $D region 0 220 160 120 region 160 220 160 120 region 320 220 160 120 region 0 340 160 120 region 160 340 160 120 region 320 340 160 120 region 0 460 160 120 region 160 460 160 120 region 320 460 160 120 region 160 580 160 120
end
touch   240 735                                   # Next
wait    region 45 205 390 20 == 48a9f13a9ede839c within 20s   # "Verifying PIN code..."
wait    region 45 205 390 20 != 48a9f13a9ede839c within 300s
settle  2s within 60s
png     menu-load.png                             # ..., "Load key from smartcard"
touch   240 394                                   # Load key from smartcard
wait    region 45 205 390 20 == 48a9f13a9ede839c within 20s   # "Loading secret to the card..."
wait    region 45 205 390 20 != 48a9f13a9ede839c within 120s
settle  2s within 120s
png     loaded.png                                # "Success! Key is loaded!"
touch   240 734                                   # OK
settle  2s within 60s

# -- the key the card gave back --------------------------------------------------------
touch   240 739                                   # Settings
settle  1s within 30s
touch   240 457                                   # Show recovery phrase
settle  1s within 30s
touch   355 734                                   # Confirm
settle  1s within 30s
repeat 4
  char D $PIN $N
  tap-match $D region 0 220 160 120 region 160 220 160 120 region 320 220 160 120 region 0 340 160 120 region 160 340 160 120 region 320 340 160 120 region 0 460 160 120 region 160 460 160 120 region 320 460 160 120 region 160 580 160 120
end
touch   240 735                                   # Next
run     2s
settle  2s within 300s
png     phrase.png
capture WORDS region 60 85 175 34 nospace
append  WORDS region 60 119 175 34 nospace
append  WORDS region 60 153 175 34 nospace
append  WORDS region 60 187 175 34 nospace
append  WORDS region 60 221 175 34 nospace
append  WORDS region 60 255 175 34 nospace
append  WORDS region 60 289 175 34 nospace
append  WORDS region 60 323 175 34 nospace
append  WORDS region 60 357 175 34 nospace
append  WORDS region 60 391 175 34 nospace
append  WORDS region 60 425 175 34 nospace
append  WORDS region 60 459 175 34 nospace
btc     mnemonic "$WORDS" count 12
btc     fingerprint "$WORDS" 73c5da0a
