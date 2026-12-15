# Jade Core: from a freshly written flash to the first screen of a Jade
# with no wallet. The Plus's board without its camera, so its carousel has
# no "Scan SeedQR": Set Up Jade, then Options. Its RPC is answered over
# USB as on the Plus.
#
#   wltemu script scenarios/jade-core/boot.wlt

model   jade-core
image   fw:1.0.42
font    jade-plus.glyphs

wait    region 0 90 190 40 ~ "Set Up Jade"     within 15s
expect  region 0 140 320 30 ~ "Uninitialized"
settle  500ms                                  within 5s
png     jade-core-first-screen.png

press   right
wait    region 0 90 190 40 ~ "Options"         within 5s
press   left
wait    region 0 90 190 40 ~ "Set Up Jade"     within 5s

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE_V2C JADE_VERSION=1.0.42 JADE_STATE=UNINIT   within 10s
