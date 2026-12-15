# SeedSigner on the Raspberry Pi Zero, from power-on to BIP-39's test
# mnemonic "abandon x11 about" loaded through the camera as a SeedQR:
# shared by the SeedSigner scenarios (`include load-abandon.inc`), ending
# at `checkpoint seedsigner-abandon` on the seed's options (Scan
# transaction selected). Sets $WORDS.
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

# Done: the seed's options, its fingerprint for a title (the first entry
# is "Scan transaction", "Scan PSBT" before 0.8.5).
press   press
wait    region 86 10 110 26 ~ "73c5da0a" within 30s
settle  500ms                             within 10s
capture FP2 region 86 10 110 26 nospace
btc     fingerprint $WORDS $FP2
checkpoint seedsigner-abandon
