# Trezor Safe 7: restore a wallet over THP, natively.
#
# wltemu is the host and speaks THP: it pairs (the code read off the
# screen), then sends RecoveryDevice and types the 12 words on the
# device's multi-tap keyboard (recover-abandon.inc). Then on a session
# with the seed: the addresses and the account xpub, each checked by
# wltemu's own BIP-39/32.

include recover-abandon.inc

trezor  send   GetAddress address_n=m/84h/0h/0h/0/0 script_type=SPENDWITNESS
trezor  expect Address address=bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu within 60s
btc     address "$MNEMONIC" m/84h/0h/0h/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
trezor  send   GetAddress address_n=m/44h/0h/0h/0/0 script_type=SPENDADDRESS
trezor  expect Address address=1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA within 60s
btc     address "$MNEMONIC" m/44h/0h/0h/0/0 1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA
trezor  send   GetPublicKey address_n=m/84h/0h/0h script_type=SPENDWITNESS
trezor  expect PublicKey within 60s
capture XPUB trezor xpub
btc     xpub "$MNEMONIC" m/84h/0h/0h $XPUB
png     restored.png
