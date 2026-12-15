# Jade v1.1 from a freshly written flash to its first screen ("Set Up
# Jade" on a unit with no wallet, "Setup Jade" before 1.0.37), "Set Up
# Jade" selected. The selected tile's label is `region 0 70 150 28`.

model   jade-v1-1
image   fw:1.0.42
font    jade-v1-1.glyphs

wait    region 0 70 150 28 ~ "Jade"            within 15s
settle  500ms                                  within 5s
