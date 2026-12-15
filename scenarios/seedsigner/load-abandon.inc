# SeedSigner on the Raspberry Pi Zero, from power-on to BIP-39's test
# mnemonic "abandon x11 about" loaded through the camera as a SeedQR:
# shared by the SeedSigner scenarios (`include load-abandon.inc`), ending
# at `checkpoint seedsigner-abandon` on the seed's options (Scan
# transaction selected). Sets $WORDS. `scan-abandon.inc` scans it; Done
# finalizes it without a passphrase.

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include scan-abandon.inc

# Done: the seed's options, its fingerprint for a title (the first entry
# is "Scan transaction", "Scan PSBT" before 0.8.5).
press   press
wait    region 86 10 110 26 ~ "73c5da0a" within 30s
settle  500ms                             within 10s
capture FP2 region 86 10 110 26 nospace
btc     fingerprint $WORDS $FP2
checkpoint seedsigner-abandon
