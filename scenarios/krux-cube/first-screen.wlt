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

# Kboot, MaixPy, Krux's splash, then its first screen: the disclaimer
# (two pages, which A takes) or, before the releases that have one
# (the 2022 and 2023 releases), the login menu straight away. Not `boot.inc`, so
# that one scenario boots every release. The login menu is known by its
# second entry: the 2022 releases draw the selected one in an outline box,
# which reads as one glyph.
repeat  80
  run   500ms
  break if screen ~ "research and"
  break if screen ~ "New Mnemonic"
end
repeat  2
  break if screen ~ "New Mnemonic"
  settle 700ms                            within 10s
  mark  screen
  press a
  wait  screen changed                    within 10s
end
wait    screen ~ "New Mnemonic"           within 10s
settle  700ms                             within 10s
png     krux-cube-first.png
expect  screen ~ "Settings"
expect  screen ~ "About"

# Three on, two back to New Mnemonic, and in: its menu is not Load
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
