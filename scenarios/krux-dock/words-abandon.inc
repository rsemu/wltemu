# Krux on the Maix Dock, from a freshly flashed NOR to BIP-39's test
# mnemonic "abandon x11 about" loaded through the camera, up to the wallet
# card (Load Wallet / Passphrase / Customize): shared by the Krux scenarios
# (`include words-abandon.inc`; `load-abandon.inc` goes on to load the
# wallet), ending at `checkpoint krux-dock-abandon-card`. Sets $WORDS.
#
# The boot to the login menu is `boot.inc` (the real boot chain, Krux
# v26.11.0, and how the buttons are pressed). The fingerprint (73c5da0a)
# is read off the words screen and checked against the words.

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc

env WORDS abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about

# The words are what the device must show; check them offline first.
btc     mnemonic $WORDS count 12

# Load Mnemonic; "QR Code" is the first of its sources.
press   a
wait    screen ~ "QR Code"                within 10s
settle  700ms                             within 10s

# The scanner: hold the mnemonic as a plain-text QR code in front of the
# lens; Krux decodes it and lists the words with the fingerprint.
camera  qr $WORDS
press   a
wait    screen ~ "BIP39 Mnemonic"         within 30s
settle  700ms                             within 10s
camera  none
png     krux-dock-words.png
expect  screen ~ "11. abandon"
# "@ 73c5da0a", the '@' left out.
capture FP region 92 20 90 18 nospace
btc     fingerprint $WORDS $FP

# Go: the wallet card (fingerprint, network, policy, path), "Load Wallet"
# selected.
press   a
wait    screen ~ "Load Wallet"            within 30s
settle  700ms                             within 10s
png     krux-dock-card.png
expect  region 12 12 216 76 ~ "Single-sig"
checkpoint krux-dock-abandon-card
