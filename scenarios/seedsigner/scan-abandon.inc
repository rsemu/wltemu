# SeedSigner on the Raspberry Pi Zero, from power-on to BIP-39's test
# mnemonic "abandon x11 about" scanned through the camera as a SeedQR,
# ending at `checkpoint seedsigner-finalize` on Finalize Seed (Done
# selected, "BIP-39 Passphrase" under it): shared by `load-abandon.inc` and
# `passphrase.wlt` (`include scan-abandon.inc`). Sets $WORDS.
#
# A SeedQR (SeedSigner's own format, docs/seed_qr in its repository) is
# the words' BIP-39 indexes, four decimal digits each, as one numeric QR
# code: abandon is 0000, about 0003. The fingerprint (73c5da0a) is read
# off Finalize Seed and checked against the words.

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include boot.inc

env WORDS abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
btc     mnemonic $WORDS count 12

# Scan (selected on Home): the scanner, the camera's picture live on the
# panel. Hold the SeedQR in front of the lens.
mark    screen
press   press
wait    screen changed                    within 30s
run     1s
camera  qr 000000000000000000000000000000000000000000000003
wait    screen ~ "Finalize Seed"          within 30s
camera  none
settle  500ms                             within 10s
png     seedsigner-finalize.png
capture FP region 94 92 98 24 nospace
btc     fingerprint $WORDS $FP
checkpoint seedsigner-finalize
