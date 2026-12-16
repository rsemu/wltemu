# Jade Plus and Core from a freshly written flash to the first screen
# ("Set Up Jade" on a unit with no wallet, "Setup Jade" before 1.0.37),
# that tile selected. The selected tile's label is `region 0 90 190 40`.

wait    region 0 90 190 40 ~ "Jade"            within 15s
settle  500ms                                  within 5s
