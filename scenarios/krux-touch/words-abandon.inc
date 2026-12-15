# Krux on the 240 x 320 touch boards, from a freshly flashed NOR to BIP-39's
# test mnemonic "abandon x11 about" loaded through the camera, up to the
# wallet card: shared by the scenarios here (`include words-abandon.inc`;
# `load-abandon.inc` goes on to load the wallet), ending at `checkpoint
# krux-touch-abandon-card`. Sets $WORDS.
#
# The boot to the login menu is `boot.inc`. The fingerprint (73c5da0a) is
# read off the words screen and checked against the words.

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc

env WORDS abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about

btc     mnemonic $WORDS count 12

# Load Mnemonic (the top band), then QR Code (the top band of its sources).
touch   120 34
wait    screen ~ "QR Code"                within 10s
settle  700ms                             within 10s

# The scanner: hold the mnemonic as a plain-text QR code in front of the
# lens; Krux decodes it and lists the words with the fingerprint.
camera  qr $WORDS
touch   120 34
wait    screen ~ "BIP39 Mnemonic"         within 30s
settle  700ms                             within 10s
camera  none
png     krux-touch-words.png
expect  screen ~ "11. abandon"
expect  screen ~ "12. about"
# "@ 73c5da0a" under the title, the '@' (the fingerprint icon) left out.
capture FP region 92 20 90 18 nospace
btc     fingerprint $WORDS $FP

# Go (bottom right): the wallet card.
touch   180 298
wait    screen ~ "Load Wallet"            within 30s
settle  700ms                             within 10s
png     krux-touch-card.png
checkpoint krux-touch-abandon-card
