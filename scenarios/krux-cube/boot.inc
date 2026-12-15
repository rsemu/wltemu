# Krux on the Maix Cube, from a freshly flashed NOR to the login menu: the
# real boot chain (boot ROM, Kboot, MaixPy), Krux v26.11.0's `maixpy_cube`
# build, its splash and disclaimer. Shared by the Cube's scenarios
# (`include boot.inc`), ending at `checkpoint krux-cube-login` with "Load
# Mnemonic" selected.
#
# The Cube's three-way button: `a` enter, `b` next, `c` previous (the
# StickV's `a`, `b` and `power`). Krux draws the Cube as it draws the
# StickV (`has_minimal_display`, the same 8 x 14 font), on 240 x 240, so
# the StickV's font reads it (`krux-m5stickv.glyphs`). Each press waits for
# its page's text and then 700 ms of a still screen.

model   krux-cube
image   fw:26.11.0
font    krux-m5stickv.glyphs

wait    screen ~ "research and"           within 40s
settle  700ms                             within 10s
png     krux-cube-disclaimer.png
press   a
wait    screen ~ "I understand"           within 10s
settle  700ms                             within 10s
press   a
settle  700ms                             within 10s

wait    screen ~ "Load Mnemonic"          within 10s
settle  700ms                             within 10s
png     krux-cube-login.png
checkpoint krux-cube-login
