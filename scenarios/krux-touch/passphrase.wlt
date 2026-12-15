# Krux on the 240 x 320 touch boards: "abandon x11 about" with the BIP-39 passphrase
# TREZOR, typed on Krux's on-screen keypad by tapping its keys. The
# passphrase seed's fingerprint is read off the screen where Krux shows it
# after the passphrase, and its first receive address read off the
# address screen as text and from its QR code, each checked against the
# words and the passphrase (the values are computed by the `btc` steps,
# not compared with constants).
#
# The keypad (Krux's `Keypad`: 30 cells, five a row, 64 pixels square from
# row 83) holds a keyset, then "ABC" (the next keyset), "<", "Esc" and
# "Go", each row left to right ("a b c d e"; Go bottom right, as Krux
# lays it out: docs/wallets/krux.md, "The panel's mirror"). Columns at x
# 36, 98, 160, 222, 284; rows at y 114, 178, 242, 306, 370, 434.
#
#   wltemu script scenarios/krux-touch/passphrase.wlt [--prefix-state DIR]

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

include words-abandon.inc

# The wallet card: Passphrase (its second band) -> Type BIP39 Passphrase.
touch   120 171
wait    screen ~ "Type BIP39"             within 10s
settle  700ms                             within 10s
touch   120 53
wait    screen ~ "Passphrase"             within 10s
settle  700ms                             within 10s
png     krux-touch-keypad.png

# "ABC": upper case.
touch   74 289
wait    screen ~ "swipe"                  within 10s
settle  700ms                             within 10s
png     krux-touch-keypad-upper.png
# T, R, E, Z, O, R.
touch   213 204
settle  500ms                             within 10s
touch   120 204
settle  500ms                             within 10s
touch   213 76
settle  500ms                             within 10s
touch   27 289
settle  500ms                             within 10s
touch   213 161
settle  500ms                             within 10s
touch   120 204
settle  500ms                             within 10s
png     krux-touch-keypad-trezor.png
expect  screen ~ "TREZOR"
# Go.
touch   213 289

# The passphrase seed's fingerprint and the passphrase, then Proceed (Yes).
wait    screen ~ "Passphrase (6):"      within 30s
settle  700ms                             within 10s
png     krux-touch-passphrase.png
expect  screen ~ "TREZOR"
capture PFP region 92 9 90 18 nospace
btc     fingerprint $WORDS $PFP passphrase TREZOR
touch   180 295

# Back on the wallet card, with the passphrase: Load Wallet.
wait    screen ~ "Load Wallet"            within 30s
settle  700ms                             within 10s
png     krux-touch-passphrase-card.png
expect  region 12 12 216 76 ~ "Passphrase (6)"
touch   120 114
wait    screen ~ "Backup Mnemonic"        within 60s
settle  700ms                             within 10s

# The first receive address of the passphrase wallet, as text and from its
# QR code.
include address.inc
png     krux-touch-passphrase-address.png
btc     address $WORDS m/84h/0h/0h/0/0 $A1$A2 passphrase TREZOR
capture QA qr
btc     address $WORDS m/84h/0h/0h/0/0 $QA passphrase TREZOR
