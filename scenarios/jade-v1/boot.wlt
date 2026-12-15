# Jade v1.0: from a freshly written flash to the first screen of a Jade
# with no wallet, its carousel driven with the wheel (each `wheel-right` /
# `wheel-left` press turns it one detent: src/wallet/jade.rs), and its RPC
# answered on the serial link. Same screen as the v1.1's.
#
#   wltemu script scenarios/jade-v1/boot.wlt

model   jade-v1
image   fw:1.0.42
font    jade-v1-1.glyphs

wait    region 0 70 150 28 ~ "Jade"            within 15s
expect  region 0 105 240 30 ~ "Uninitialized"
settle  500ms                                  within 5s
png     jade-v1-first-screen.png

press   wheel-right
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   wheel-right
wait    region 0 70 150 28 ~ "Option"          within 5s
press   wheel-left
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   wheel-left
wait    region 0 70 150 28 ~ "Jade"            within 5s

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE JADE_VERSION=1.0.42 JADE_STATE=UNINIT   within 10s
