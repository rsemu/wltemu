# Jade Plus and Core from a freshly written flash to the first screen
# ("Set Up Jade" on a unit with no wallet), "Set Up Jade" selected. The
# selected tile's label is `region 0 90 190 40`.

wait    region 0 90 190 40 ~ "Set Up Jade"     within 15s
settle  500ms                                  within 5s
