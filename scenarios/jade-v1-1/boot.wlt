# Jade v1.1: from a freshly written flash to the first screen of a Jade
# with no wallet, and its carousel driven with the jog switch.
#
# The screen is 240 x 135 in landscape: a title bar (the unit's name,
# "Jade" and the last three bytes of its MAC, minted from the machine
# seed), a carousel of tiles whose selected one is the left one
# (`region 0 70 150 28` reads its label: "Set Up Jade", "Setup Jade"
# before 1.0.37), and a status line.
#
#   wltemu script scenarios/jade-v1-1/boot.wlt

model   jade-v1-1
image   fw:1.0.42
font    jade-v1-1.glyphs

wait    region 0 70 150 28 ~ "Jade"            within 15s
expect  region 0 105 240 30 ~ "Uninitialized"
expect  region 27 0 100 28 ~ "Jade "
settle  500ms                                  within 5s
png     jade-first-screen.png

# The jog switch steps the carousel. The first press after start-up is
# swallowed (it only wakes the UI, as rsemu's notes on this board say too),
# so the first step takes two.
press   right
run     1s
press   right
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   right
wait    region 0 70 150 28 ~ "Option"          within 5s
press   left
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   left
wait    region 0 70 150 28 ~ "Jade"            within 5s
