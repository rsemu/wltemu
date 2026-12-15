# Krux on the 240 x 320 touch boards (Yahboom by default; `--model` for
# the WonderMV, WonderK PRO, TZT or Embed Fire): the release boots to
# Krux's first screens and the touch panel drives them. The scenario the
# release matrix runs on every version (docs/wallets/krux.md, "The other
# boards").
#
#   wltemu matrix --scenario scenarios/krux-touch/first-screen.wlt \
#       --model krux-tzt --versions all --jobs 2
#
# About 9 s of virtual time.

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc
expect  screen ~ "New Mnemonic"
expect  screen ~ "Settings"
expect  screen ~ "Tools"
expect  screen ~ "About"

# Load Mnemonic's sources, then back.
touch   120 34
wait    screen ~ "QR Code"                within 10s
settle  700ms                             within 10s
png     krux-touch-load.png
expect  screen ~ "From Storage"
expect  screen ~ "Other Formats"
touch   120 284
wait    screen ~ "Load Mnemonic"          within 10s
settle  700ms                             within 10s
