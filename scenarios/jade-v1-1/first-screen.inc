# Jade v1.1 from a freshly written flash to its first screen ("Set Up
# Jade" on a unit with no wallet), the UI woken: the first press after
# start-up is swallowed, so a step forward and back wakes it and leaves
# "Set Up Jade" selected ("Setup Jade" before 1.0.37). The selected tile's label is
# `region 0 70 150 28`.

model   jade-v1-1
image   fw:1.0.42
font    jade-v1-1.glyphs

wait    region 0 70 150 28 ~ "Jade"            within 15s
settle  500ms                                  within 5s
press   right
run     1s
press   right
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   left
wait    region 0 70 150 28 ~ "Jade"            within 5s
