# SeedSigner on the Raspberry Pi Zero: restore BIP-39's test mnemonic
# through the camera, as a SeedQR, and check the fingerprint it shows and
# the account key it exports against the words.
#
# `load-abandon.inc` boots the card and scans the SeedQR; the fingerprint
# (73c5da0a) is read off Finalize Seed and the seed's options. Then Export
# xpub -> Single Sig -> Native Segwit -> Static: SeedSigner warns about
# privacy, shows the key's details and then its QR code, which is read off
# the screen: `[73c5da0a/84h/0h/0h]zpub...`, the key with its origin,
# checked by `btc xpub` (fingerprint, path and key) against the words.
#
# The export as written is 0.8.7's and later's: before it, Export xpub asks
# for a coordinator (BlueWallet, Nunchuk, Sparrow, Specter Desktop, Keeper)
# and its QR code is that coordinator's format, so earlier releases pass
# the fingerprint checks of `load-abandon.inc` and stop at the script type.
#
#   wltemu script scenarios/seedsigner/restore.wlt [--prefix-state DIR]

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include load-abandon.inc

# Export xpub, the second entry ("Export Xpub" before 0.8.5).
press   down
wait    region 14 95 212 28 ~ "Export"   within 10s
settle  500ms                             within 10s
press   press
wait    region 14 113 212 27 ~ "Single Sig"   within 30s
settle  500ms                             within 10s
press   press
wait    region 14 131 212 27 ~ "Native Segwit" within 30s
settle  500ms                             within 10s
press   press
wait    screen ~ "Xpub QR Format"         within 30s
settle  500ms                             within 10s
press   down
wait    region 14 204 212 27 ~ "Static"   within 10s
settle  500ms                             within 10s
press   press

# The privacy warning and the details pulse an orange frame, so the screen
# never settles: wait for their text instead.
wait    region 50 10 185 28 ~ "Caution"   within 30s
run     500ms
press   press
wait    region 50 10 185 28 ~ "Xpub Details" within 60s
run     500ms
png     seedsigner-xpub-details.png
press   press

# The QR code of the key with its origin.
mark    screen
wait    screen changed                    within 60s
run     2s
png     seedsigner-xpub-qr.png
capture XPUB qr                           within 30s
btc     xpub $WORDS m/84h/0h/0h $XPUB
