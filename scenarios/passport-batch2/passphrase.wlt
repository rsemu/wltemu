# Foundation Passport (Batch 2), v2.4.0: the restored "abandon x11 about"
# (`abandon.inc`) with the passphrase TREZOR typed on the device, checked
# independently (wltemu's btc steps, outscript). As the Founder's
# `scenarios/passport/passphrase.wlt`, on this board's screens.
#
# More (right of the account) -> Enter Passphrase. The entry starts in
# capitals and letters are multi-tap on the phone keypad: T = 8, R = 777,
# E = 33, Z = 9999, O = 666, R = 777 (each a different key from the one
# before, so no pause is needed between letters). The device then shows
# the passphrase wallet's fingerprint and asks whether it is correct.
#
# Checks:
# - the fingerprint it shows (B4E3F5ED) is BIP-39's seed of the words with
#   passphrase TREZOR;
# - the first receive address of the passphrase wallet, as text and from
#   its QR code (`address.inc`), is that seed's m/84'/0'/0'/0/0, and not
#   the empty passphrase's.
#
#   wltemu script scenarios/passport-batch2/passphrase.wlt [--prefix-state DIR]

include abandon.inc

press   right
wait    region 10 55 220 235 ~ "Enter Passphrase"      within 10s
press   down
press   select
wait    region 10 55 220 235 ~ "with care"             within 10s
press   select
# The entry's title sits on the grey strip over the card.
wait    region 40 60 160 25 ~ "Enter Passphrase"       within 10s
keytime 100ms 200ms
type    8777339999666777
keytime 100ms 200ms settle 400ms
png     passport-passphrase.png
press   select
wait    region 10 55 220 235 ~ "Fingerprint correct"   within 30s
settle  500ms                                          within 10s
capture FP region 10 230 220 24 nospace
png     passport-passphrase-fingerprint.png
btc     fingerprint $WORDS $FP passphrase TREZOR
press   select
wait    region 10 55 220 235 ~ "Clear Passphrase"      within 10s
press   left
wait    region 10 55 220 235 ~ "Account Tools"         within 10s

include address.inc
btc     address $WORDS m/84'/0'/0'/0/0 $AT passphrase TREZOR
btc     address $WORDS m/84'/0'/0'/0/0 $A passphrase TREZOR
