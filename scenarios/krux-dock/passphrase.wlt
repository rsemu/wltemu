# Krux on the Maix Dock: "abandon x11 about" with the BIP-39 passphrase
# TREZOR, typed on Krux's on-screen keypad. The passphrase seed's
# fingerprint is read off the screen where Krux shows it (after the
# passphrase, on the wallet card, in the status bar) and its first receive
# address read off the address screen as text and from its QR code, each
# checked against the words and the passphrase (the values are computed by
# the `btc` steps, not compared with constants).
#
# The keypad (Krux's `Keypad`: 30 cells, five a row) holds a keyset and then
# "ABC" (the next keyset), "<", "Esc" and "Go", walked with the encoder: a
# detent `cw` moves to the next cell, `ccw` to the previous one (wrapping),
# its push (`a`) presses the cell. The cursor starts on the first key of a
# keyset and stays where a key was pressed. Lower case first: four back from
# "a" is "ABC", which turns to upper case; then T (19), R (17), E (4), Z
# (25), O (14), R (17), Go (29), as on the StickV.
#
#   wltemu script scenarios/krux-dock/passphrase.wlt [--prefix-state DIR]

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include words-abandon.inc

# The wallet card: Passphrase -> Type BIP39 Passphrase.
press   cw
settle  700ms                             within 10s
press   a
wait    screen ~ "Type BIP39"             within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "Passphrase"             within 10s
settle  700ms                             within 10s
png     krux-dock-keypad.png

# "ABC": four back from "a".
repeat  4
press   ccw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
png     krux-dock-keypad-upper.png
# T: eleven back from "A".
repeat  11
press   ccw
settle  300ms                             within 5s
end
press   a
wait    screen ~ "T"                      within 5s
settle  500ms                             within 5s
# R: two back.
repeat  2
press   ccw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
# E: thirteen back.
repeat  13
press   ccw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
# Z: nine back (past "A", round through Go, Esc, "<", "ABC").
repeat  9
press   ccw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
# O: eleven back.
repeat  11
press   ccw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
# R: three on.
repeat  3
press   cw
settle  300ms                             within 5s
end
press   a
settle  500ms                             within 5s
png     krux-dock-keypad-trezor.png
expect  screen ~ "TREZOR"
# Go: twelve on.
repeat  12
press   cw
settle  300ms                             within 5s
end
press   a

# The passphrase seed's fingerprint and the passphrase, then Proceed.
wait    screen ~ "Passphrase (6):"        within 30s
settle  700ms                             within 10s
png     krux-dock-passphrase.png
expect  screen ~ "TREZOR"
capture PFP region 92 9 90 18 nospace
btc     fingerprint $WORDS $PFP passphrase TREZOR
press   a

# Back on the wallet card, with the passphrase: Load Wallet.
wait    screen ~ "Load Wallet"            within 30s
settle  700ms                             within 10s
png     krux-dock-passphrase-card.png
expect  region 12 12 216 76 ~ "Passphrase (6)"
capture CFP region 92 12 90 14 nospace
btc     fingerprint $WORDS $CFP passphrase TREZOR
press   a
wait    screen ~ "Backup Mnemonic"        within 60s
settle  700ms                             within 10s
capture SFP region 92 0 90 20 nospace
btc     fingerprint $WORDS $SFP passphrase TREZOR

# Address -> List Addresses -> Receive -> the first address (as in
# restore-camera.wlt), as text and as its QR code.
press   cw
press   cw
press   cw
press   a
wait    screen ~ "List Addresses"         within 10s
settle  700ms                             within 10s
press   cw
press   a
wait    screen ~ "Receive"                within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "0. bc1q"                within 30s
settle  700ms                             within 10s
mark    screen
press   a
wait    screen changed                    within 30s
settle  700ms                             within 10s
png     krux-dock-passphrase-address.png
capture A1 region 30 254 210 18 nospace
capture A2 region 0 271 240 18 nospace
btc     address $WORDS m/84h/0h/0h/0/0 $A1$A2 passphrase TREZOR
capture QA qr
btc     address $WORDS m/84h/0h/0h/0/0 $QA passphrase TREZOR
