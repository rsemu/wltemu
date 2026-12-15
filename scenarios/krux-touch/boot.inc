# Krux on the 240 x 320 touch boards (Yahboom, WonderMV, WonderK PRO, TZT,
# Embed Fire), from a freshly flashed NOR to the login menu: the real boot
# chain (boot ROM, Kboot, MaixPy), Krux v26.11.0's `maixpy_<board>` build,
# its splash and disclaimer. Shared by the scenarios in this directory
# (`include boot.inc`), ending at `checkpoint krux-touch-login`.
#
# The five boards draw the same screens pixel for pixel (Krux lays a 240 x
# 320 portrait display out the same way on each, in the same 8 x 16 font),
# so one set of scenarios runs on all of them: `model` below is the Yahboom,
# and `--model krux-wonder-mv` (`krux-wonder-k`, `krux-tzt`,
# `krux-embed-fire`) runs another, on `wltemu script` and `wltemu matrix`
# alike. Krux on a touchscreen lays every menu out as full-width bands and
# takes a tap anywhere in a band as that entry; the scenarios tap. Krux
# takes input only once a page has settled, so each tap waits for its
# page's text and then 700 ms of a still screen.

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

# Kboot, MaixPy, Krux's splash, then its disclaimer.
wait    screen ~ "research and"           within 40s
settle  700ms                             within 10s
png     krux-touch-disclaimer.png
touch   120 160
wait    screen ~ "I understand"           within 10s
settle  700ms                             within 10s
touch   120 100

# The login menu: five bands, Load Mnemonic at the top.
wait    screen ~ "Load Mnemonic"          within 10s
settle  700ms                             within 10s
png     krux-touch-login.png
checkpoint krux-touch-login
