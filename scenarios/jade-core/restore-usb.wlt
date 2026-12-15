# Jade Core: restore "abandon x11 about" as a temporary signer, by word
# number, and check over Jade's CBOR RPC on its USB link that the wallet
# is that mnemonic's, as `scenarios/jade-v1-1/restore-usb.wlt` does on the
# v1.1 (`../jade-plus/restore-abandon.inc`).
#
#   wltemu script scenarios/jade-core/restore-usb.wlt

model   jade-core
image   fw:1.0.42
font    jade-plus.glyphs
env     OPTIONS 1
env     TO12 0

include ../jade-plus/restore-abandon.inc

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE_V2C JADE_STATE=TEMP

jade    send auth_user network=mainnet
jade    expect ok =true                        within 10s

jade    send get_xpub network=mainnet path=path:m/84h/0h/0h
jade    expect ok                              within 20s
btc     xpub "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" m/84h/0h/0h $JADE

# The first receive address, shown on the screen for the user to confirm.
jade    send get_receive_address network=mainnet path=path:m/84h/0h/0h/0/0 variant=wpkh(k)
# Jade shows it to be verified: the back arrow is selected, the tick one
# step forward.
# The Plus's screen shows it in groups of four.
wait    screen ~ "cr8t e4kr 609g"               within 20s
expect  screen ~ "cawu tmr"
png     jade-core-address.png
press   right
settle  300ms                                  within 5s
press   front
jade    expect ok =bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu   within 20s
btc     address "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" m/84h/0h/0h/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
