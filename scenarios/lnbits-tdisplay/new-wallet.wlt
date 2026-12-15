# LNbits hardware wallet (Bowser) on the LILYGO T-Display: a new wallet
# from the device's hardware RNG, its 24 words read off the screen.
#
# `/wipe <password>` over the encrypted session makes a 24-word wallet from
# the ESP32's RNG (health-checked, SHA-256 conditioned: the README's
# *Entropy lines*) and keeps it password-protected in SPIFFS (100 000
# rounds of PBKDF2, about 35 s on the board). The words are read off the
# screen (`read-words.inc`), checked as a valid BIP-39 mnemonic, and the
# BIP-84 account key and master fingerprint the device reports are that
# mnemonic's.
#
#   wltemu script scenarios/lnbits-tdisplay/new-wallet.wlt

include start.inc

lnbits  send /wipe password1
wait    screen ~ "Resetting"                    within 5s
lnbits  expect /wipe 1                          within 120s
wait    screen ~ "Successfully wiped"           within 5s

include read-words.inc
btc     mnemonic "$WORDS" count 24

lnbits  send /xpub Mainnet m/84'/0'/0'
lnbits  expect /xpub 1                          within 30s
nth     XPUB "$LNBITS" 1
nth     FP "$LNBITS" 2
btc     xpub "$WORDS" m/84h/0h/0h $XPUB
btc     fingerprint "$WORDS" $FP
# The device shows the key as a QR code too, upper-cased for the code's
# alphanumeric mode (`toggleDatanAndQR`, `wallet/700_commands.ino`): read,
# it is the key above in capitals, which a wallet reading it would have to
# take as such (base58 is case-sensitive).
capture QR qr                                   within 10s
