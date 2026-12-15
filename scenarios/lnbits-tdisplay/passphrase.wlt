# LNbits hardware wallet (Bowser) on the LILYGO T-Display: "abandon x11
# about" with the BIP-39 passphrase "TREZOR".
#
# `/password <password> <passphrase>` unlocks the stored wallet (another
# 100 000 rounds of PBKDF2) and sets the passphrase for the session
# (`wallet/713_cmd_password_check.ino`). The BIP-84 account key is then the
# mnemonic's with that passphrase, and not the one without.
#
#   wltemu script scenarios/lnbits-tdisplay/passphrase.wlt

include start.inc

env     ABANDON "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
lnbits  send /restore password1 $ABANDON
lnbits  expect /restore 1                       within 120s

lnbits  send /password password1 TREZOR
lnbits  expect /password 1                      within 120s
wait    screen ~ "Password correct"             within 5s

lnbits  send /xpub Mainnet m/84'/0'/0'
lnbits  expect /xpub 1                          within 30s
nth     XPUB "$LNBITS" 1
nth     FP "$LNBITS" 2
btc     xpub "$ABANDON" m/84h/0h/0h $XPUB passphrase TREZOR
btc     fingerprint "$ABANDON" $FP passphrase TREZOR
