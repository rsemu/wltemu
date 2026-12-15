# SeedSigner on the Raspberry Pi Zero: restore BIP-39's test mnemonic
# through the camera, as a SeedQR, and check the fingerprint it shows and
# the account key it exports against the words.
#
# `load-abandon.inc` boots the card and scans the SeedQR; the fingerprint
# (73c5da0a) is read off Finalize Seed and the seed's options. Then
# `export-xpub.inc` exports the native segwit account key and reads its QR
# code (`[73c5da0a/84h/0h/0h]zpub...`, the key with its origin), checked by
# `btc xpub` (fingerprint, path and key) against the words: a Static code
# from 0.8.7, Specter Desktop's parts before it.
#
#   wltemu script scenarios/seedsigner/restore.wlt [--prefix-state DIR]

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include load-abandon.inc

include export-xpub.inc
btc     xpub $WORDS m/84h/0h/0h $XPUB
