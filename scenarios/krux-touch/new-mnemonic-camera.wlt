# Krux on the 240 x 320 touch boards: a new mnemonic from the camera's entropy. New
# Mnemonic -> Via Camera -> 12 words, a picture of noise in front of the
# lens (`camera noise`), Krux's preview, its Shannon-entropy screen and
# the SHA-256 of the snapshot, then the words. Every step is a tap.
#
# Checked by code that is not Krux's: the twelve words read off the screen
# are a valid BIP-39 mnemonic, the fingerprint Krux shows under them is
# theirs, and the first receive address (text and QR code) is their BIP-84
# address. The words themselves depend on the scene, which is seeded, so a
# run is reproducible; they are not compared with constants.
#
#   wltemu script scenarios/krux-touch/new-mnemonic-camera.wlt [--prefix-state DIR]

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc

# New Mnemonic (the second band) -> Via Camera (the first) -> 12 words.
touch   120 92
wait    screen ~ "Via Camera"             within 10s
settle  700ms                             within 10s
touch   120 49
wait    screen ~ "12 words"               within 10s
settle  700ms                             within 10s
touch   120 56
wait    screen ~ "Proceed?"               within 10s
settle  700ms                             within 10s
expect  screen ~ "entropy to"

# Yes (the right of the two): the camera preview, noise in front of the
# lens, rated under it. The preview moves, so it is given a second once
# the rating shows, then a tap takes the snapshot.
camera  noise
touch   180 295
wait    region 0 288 240 32 ~ "Estimated entropy:"   within 30s
run     1s
png     krux-touch-entropy-preview.png
touch   120 160
wait    screen ~ "bits/px"                within 30s
settle  700ms                             within 10s
png     krux-touch-entropy-shannon.png
touch   120 160
wait    screen ~ "snapshot:"              within 10s
settle  700ms                             within 10s
camera  none
touch   120 160

# The new words, with the fingerprint.
wait    screen ~ "BIP39 Mnemonic"         within 30s
settle  700ms                             within 10s
png     krux-touch-new-words.png
capture NEW region 0 44 240 236 words
btc     mnemonic "$NEW" count 12
capture FP region 92 20 90 18 nospace
btc     fingerprint "$NEW" $FP

# Go: the wallet card, then Continue (the first band under it).
touch   180 298
wait    screen ~ "Continue"               within 30s
settle  700ms                             within 10s
expect  region 12 12 216 76 ~ "No Passphrase"
touch   120 124
wait    screen ~ "Backup Mnemonic"        within 60s
settle  700ms                             within 10s
png     krux-touch-new-loaded.png

# The first receive address, as text and from its QR code.
include address.inc
png     krux-touch-new-address.png
btc     address "$NEW" m/84h/0h/0h/0/0 $A1$A2
capture QA qr
btc     address "$NEW" m/84h/0h/0h/0/0 $QA
