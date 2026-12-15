# LNbits hardware wallet (Bowser) on the LILYGO T-Display: restore
# "abandon x11 about" over the encrypted session, and check what the
# device then derives and shows.
#
# `/restore <password> <words>` keeps the wallet password-protected in
# SPIFFS. The BIP-84 account key (and fingerprint 73c5da0a), the first
# receive address (shown on the screen for the user to compare) and the
# words read back off the screen are the mnemonic's.
#
#   wltemu script scenarios/lnbits-tdisplay/restore.wlt

include start.inc

env     ABANDON "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
lnbits  send /restore password1 $ABANDON
lnbits  expect /restore 1                       within 120s
wait    screen ~ "Restore successful"           within 5s

lnbits  send /xpub Mainnet m/84'/0'/0'
lnbits  expect /xpub 1                          within 30s
nth     XPUB "$LNBITS" 1
nth     FP "$LNBITS" 2
btc     xpub "$ABANDON" m/84h/0h/0h $XPUB
btc     fingerprint "$ABANDON" $FP
# The device shows the key as a QR code too, upper-cased for the code's
# alphanumeric mode (`toggleDatanAndQR`, `wallet/700_commands.ino`): read,
# it is the key above in capitals, which a wallet reading it would have to
# take as such (base58 is case-sensitive).
capture QR qr                                   within 10s

# The first receive address, given by the host to be compared: the device
# derives its own, refuses a mismatch, and shows it.
press   accept
settle  300ms                                   within 5s
lnbits  send /address Mainnet m/84'/0'/0'/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
lnbits  expect /address 1 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu   within 30s
# Drawn at text size 1, wrapped after 39 characters.
wait    region 0 27 240 8 ~ "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306"   within 5s
wait    region 0 35 240 9 ~ "fyu"               within 5s
png     lnbits-address.png
btc     address "$ABANDON" m/84h/0h/0h/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
