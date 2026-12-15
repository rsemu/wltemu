# Jade v1.0: restore "abandon x11 about" and check it over the RPC, as
# `scenarios/jade-v1-1/restore-usb.wlt` does on the v1.1 (whose notes
# apply): the same 240 x 135 screen and screens, the wheel turned a detent
# for each step (`wheel-left`, `wheel-right`) where the v1.1 steps its jog
# switch, the front button to select.
#
#   wltemu script scenarios/jade-v1/restore-usb.wlt

model   jade-v1
image   fw:1.0.42
font    jade-v1-1.glyphs
env     PREV wheel-left
env     NEXT wheel-right

include ../jade-v1-1/restore-abandon.inc

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE JADE_STATE=TEMP

jade    send auth_user network=mainnet
jade    expect ok =true                        within 10s

jade    send get_xpub network=mainnet path=path:m/84h/0h/0h
jade    expect ok                              within 20s
btc     xpub "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" m/84h/0h/0h $JADE

# The first receive address, shown on the screen for the user to confirm.
jade    send get_receive_address network=mainnet path=path:m/84h/0h/0h/0/0 variant=wpkh(k)
# Jade shows it to be verified: the back arrow is selected, the tick one
# step forward.
wait    region 0 40 240 22 ~ "bc1qcr8te4kr609gcawut"   within 20s
expect  region 0 62 240 22 ~ "mrza0j4xv80jy8z306fyu"
png     jade-v1-address.png
press   wheel-right
settle  300ms                                  within 5s
press   front
jade    expect ok =bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu   within 20s
btc     address "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" m/84h/0h/0h/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
