# Jade v1.1: restore "abandon x11 about" (as a temporary signer, by word
# number) and check, over Jade's CBOR RPC on its USB serial link, that the
# wallet is that mnemonic's: the version info names the board, `auth_user`
# takes the temporary wallet without a PIN, and the BIP-84 account xpub
# and first receive address are the mnemonic's (checked by
# `wltemu::drive::btc`).
#
#   wltemu script scenarios/jade-v1-1/restore-usb.wlt

env     PREV left
env     NEXT right

include ../jade-v1-1/restore-abandon.inc

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE_V1.1 JADE_STATE=TEMP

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
png     jade-address.png
press   right
settle  300ms                                  within 5s
press   front
jade    expect ok =bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu   within 20s
btc     address "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" m/84h/0h/0h/0/0 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
