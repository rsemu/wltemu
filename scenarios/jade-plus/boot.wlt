# Jade Plus: from a freshly written flash to the first screen of a Jade
# with no wallet, its carousel driven with the side buttons, and its RPC
# answered over USB (TinyUSB's CDC-ACM function on the ESP32-S3's OTG
# port, enumerated by the board's USB host).
#
# The screen is 320 x 170 in landscape; the selected tile's label is
# `region 0 90 190 40` ("Set Up Jade", "Setup Jade" before 1.0.37).
#
#   wltemu script scenarios/jade-plus/boot.wlt

model   jade-plus
image   fw:1.0.42
font    jade-plus.glyphs

wait    region 0 90 190 40 ~ "Jade"            within 15s
expect  region 0 140 320 30 ~ "Uninitialized"
expect  region 180 20 140 30 ~ "Jade "
settle  500ms                                  within 5s
png     jade-plus-first-screen.png

press   right
wait    region 0 90 190 40 ~ "Scan SeedQR"     within 5s
press   right
wait    region 0 90 190 40 ~ "Options"         within 5s
press   left
wait    region 0 90 190 40 ~ "Scan SeedQR"     within 5s
press   left
wait    region 0 90 190 40 ~ "Jade"            within 5s

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE_V2 JADE_STATE=UNINIT   within 10s
