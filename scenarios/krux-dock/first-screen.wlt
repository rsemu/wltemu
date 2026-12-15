# Krux on the Maix Dock: the release boots to Krux's first screens and the
# encoder drives them, both ways. The scenario the release matrix runs on
# every version (docs/wallets/krux.md, "The other boards").
#
#   wltemu matrix --scenario scenarios/krux-dock/first-screen.wlt --versions all --jobs 2
#
# About 10 s of virtual time.

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc
expect  screen ~ "New Mnemonic"
expect  screen ~ "Settings"
expect  screen ~ "Tools"
expect  screen ~ "About"

# Three detents on to Tools, two back to New Mnemonic, and in: its menu
# is not Load Mnemonic's (which `a` from a selection that had not moved
# would open).
press   cw
settle  700ms                             within 10s
press   cw
settle  700ms                             within 10s
press   cw
settle  700ms                             within 10s
png     krux-dock-tools.png
press   ccw
settle  700ms                             within 10s
press   ccw
settle  700ms                             within 10s
press   a
wait    screen ~ "Via Camera"             within 10s
settle  700ms                             within 10s
png     krux-dock-new.png
expect  screen !~ "QR Code"
