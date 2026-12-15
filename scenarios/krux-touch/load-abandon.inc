# Krux on the 240 x 320 touch boards, from a freshly flashed NOR to the
# wallet of BIP-39's test mnemonic "abandon x11 about" loaded through the
# camera: shared by the scenarios here (`include load-abandon.inc`), ending
# at `checkpoint krux-touch-abandon`, the home menu. Sets $WORDS.

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

include words-abandon.inc

# Load Wallet: the home menu.
touch   120 114
wait    screen ~ "Backup Mnemonic"        within 30s
settle  700ms                             within 10s
png     krux-touch-home.png
checkpoint krux-touch-abandon
