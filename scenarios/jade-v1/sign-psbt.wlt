# Jade v1.0: sign a PSBT over the serial link, as
# `scenarios/jade-v1-1/sign-psbt.wlt` does on the v1.1 (whose notes
# apply): the same 240 x 135 screen and screens, the wheel turned a detent
# for each step (`wheel-left`, `wheel-right`) where the v1.1 steps its jog
# switch, the front button to select.
#
#   wltemu script scenarios/jade-v1/sign-psbt.wlt

model   jade-v1
image   fw:1.0.42
font    jade-v1-1.glyphs
env     PREV wheel-left
env     NEXT wheel-right

include ../jade-v1-1/restore-abandon.inc

env PSBT cHNidP8BAHECAAAAAT7lkRHJCb3ITrYM+ARjkBicJf2ZlFvwAz9ESeRQRPcvAAAAAAD9////AmDqAAAAAAAAFgAUdR526BmRltRUlBxF0bOjI/FDO9ZYmAAAAAAAABYAFD40mF3Kb93J+zaZQOTH2OKHP1KcAAAAAAABAFICAAAAAaZW4WZ0x8FycXbF2oglvbjJbtrnggK01BhuSrgqCyGhAAAAAAD/////AaCGAQAAAAAAFgAUwM681sPTyox13F7GLr5VMw75EOIAAAAAAQEfoIYBAAAAAAAWABTAzrzWw9PKjHXcXsYuvlUzDvkQ4iIGAzDVT9DdQgpuX402JPXzSCyuNQ951fB1O/W+75wtka88GHPF2gpUAACAAAAAgAAAAIAAAAAAAAAAAAAAIgIDAlMkiI5Cmrjj268feAJki5zQHptBhIXF+kwbm1cA4aYYc8XaClQAAIAAAACAAAAAgAEAAAAAAAAAAA==

jade    send auth_user network=mainnet
jade    expect ok =true                        within 10s

jade    send sign_psbt network=mainnet psbt=b64:$PSBT

# The output it pays, then the fee; the change back to the wallet is not
# shown. On the review the forward arrow is selected; on "Sign
# Transaction" the cross is, and the tick one step forward.
wait    screen ~ "Output 1/1"                  within 20s
# Releases before 1.0.42 show the address cut to one line: its first
# sixteen characters.
expect  screen ~ "To: bc1qw508d6qejxtd"
expect  screen ~ "0.00060000 BTC"
png     jade-v1-psbt-output.png
press   front
# "Sign Transaction" (1.0.42), "Send Transaction" before.
wait    screen ~ " Transaction"                within 10s
expect  screen ~ "Fee: 0.00001000 BTC"
press   wheel-right
settle  300ms                                  within 5s
press   front

jade    expect ok                              within 60s
env     SIGNED $JADE
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000

# Back on its home screen, the wallet's fingerprint is the mnemonic's.
wait    region 17 105 223 30 ~ "Active 73C5DA0A"   within 10s
btc     fingerprint "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" 73C5DA0A
