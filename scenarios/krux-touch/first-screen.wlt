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

# Kboot, MaixPy, Krux's splash, then its first screen: the disclaimer
# (two pages, which a tap takes) or, before the releases that have one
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
  touch 120 100
  wait  screen changed                    within 10s
end
wait    screen ~ "New Mnemonic"           within 10s
settle  700ms                             within 10s
png     krux-touch-first.png
expect  screen ~ "Settings"
expect  screen ~ "About"

# Load Mnemonic's sources ("QR Code", "Words", ... in 2026; "Via
# Camera", "Via Manual Input" in 2024; From Storage in both), then back
# (the bottom band).
touch   120 34
wait    screen ~ "From Storage"           within 10s
settle  700ms                             within 10s
png     krux-touch-load.png
touch   120 284
wait    screen ~ "Load Mnemonic"          within 10s
settle  700ms                             within 10s
