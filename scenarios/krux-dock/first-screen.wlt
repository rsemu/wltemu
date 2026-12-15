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

# Kboot, MaixPy, Krux's splash, then its first screen: the disclaimer
# (two pages, which the push takes) or, before the releases that have one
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
png     krux-dock-first.png
expect  screen ~ "Settings"
expect  screen ~ "About"

# Three detents on (to Tools; About on 22.08, which has no Tools), two
# back to New Mnemonic, and in: its menu (Via D20 in every release; Via
# Camera from 2023) is not Load Mnemonic's (which `a` from a selection
# that had not moved would open).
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
wait    screen ~ "Via D20"                within 10s
settle  700ms                             within 10s
png     krux-dock-new.png
expect  screen !~ "QR Code"
