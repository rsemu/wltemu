# Krux on the Maix Cube: the release boots to Krux's first screens and the
# three-way button drives them, both ways. The scenario the release matrix
# runs on every version (docs/wallets/krux.md, "The other boards").
#
#   wltemu matrix --scenario scenarios/krux-cube/first-screen.wlt --versions all --jobs 2
#
# About 10 s of virtual time.

model   krux-cube
image   fw:26.11.0
font    krux-m5stickv.glyphs

include boot.inc
expect  screen ~ "New Mnemonic"
expect  screen ~ "Settings"

# Three on to Tools, two back to New Mnemonic, and in: its menu is not Load
# Mnemonic's.
press   b
settle  700ms                             within 10s
press   b
settle  700ms                             within 10s
press   b
settle  700ms                             within 10s
press   c
settle  700ms                             within 10s
press   c
settle  700ms                             within 10s
press   a
wait    screen ~ "Via Camera"             within 10s
settle  700ms                             within 10s
png     krux-cube-new.png
expect  screen !~ "QR Code"
