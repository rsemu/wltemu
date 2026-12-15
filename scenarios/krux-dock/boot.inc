# Krux on the Maix Dock, from a freshly flashed NOR to the login menu: the
# real boot chain (boot ROM, Kboot, MaixPy), Krux v26.11.0's `maixpy_dock`
# build, its splash and disclaimer. Shared by the Dock's scenarios
# (`include boot.inc`), ending at `checkpoint krux-dock-login` with "Load
# Mnemonic" selected.
#
# The Dock as Krux builds it has a rotary click-encoder: `a` is its push
# (enter), `cw` one detent to the next entry, `ccw` one to the previous
# (the StickV's `a`, `b` and `power`). Krux takes input only once a page has
# settled, so each press waits for its page's text and then 700 ms of a
# still screen. The screens are the touch boards' 240 x 320 in the same
# font (`krux-240x320.glyphs`), laid out for buttons.

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

wait    screen ~ "research and"           within 40s
settle  700ms                             within 10s
png     krux-dock-disclaimer.png
press   a
wait    screen ~ "I understand"           within 10s
settle  700ms                             within 10s
press   a

wait    screen ~ "Load Mnemonic"          within 10s
settle  700ms                             within 10s
png     krux-dock-login.png
checkpoint krux-dock-login
