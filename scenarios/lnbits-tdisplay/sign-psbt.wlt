# LNbits hardware wallet (Bowser) on the LILYGO T-Display: sign a PSBT over
# the encrypted serial session, every output and the fee reviewed on the
# device.
#
# "abandon x11 about" restored, then the PSBT of the Jade and Krux
# scenarios (scenarios/coldcard-mk3/unsigned.psbt in Base64): it spends
# 100 000 sat from the wallet's first BIP-84 address, pays 60 000 to
# bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 and 39 000 to the wallet's
# first change address, 1 000 fee. It goes over in 64-character chunks
# (`lnbits psbt`); the device then shows each output and the fee, each
# taken with the accept button (the host cannot advance them), answers
# `/psbt-commit 1`, and on `/sign` asks once more. The signed PSBT is
# finalized and checked as Bitcoin Core would (`btc psbt`).
#
#   wltemu script scenarios/lnbits-tdisplay/sign-psbt.wlt

include start.inc

env     ABANDON "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
lnbits  send /restore password1 $ABANDON
lnbits  expect /restore 1                       within 120s

env PSBT cHNidP8BAHECAAAAAT7lkRHJCb3ITrYM+ARjkBicJf2ZlFvwAz9ESeRQRPcvAAAAAAD9////AmDqAAAAAAAAFgAUdR526BmRltRUlBxF0bOjI/FDO9ZYmAAAAAAAABYAFD40mF3Kb93J+zaZQOTH2OKHP1KcAAAAAAABAFICAAAAAaZW4WZ0x8FycXbF2oglvbjJbtrnggK01BhuSrgqCyGhAAAAAAD/////AaCGAQAAAAAAFgAUwM681sPTyox13F7GLr5VMw75EOIAAAAAAQEfoIYBAAAAAAAWABTAzrzWw9PKjHXcXsYuvlUzDvkQ4iIGAzDVT9DdQgpuX402JPXzSCyuNQ951fB1O/W+75wtka88GHPF2gpUAACAAAAAgAAAAIAAAAAAAAAAAAAAIgIDAlMkiI5Cmrjj268feAJki5zQHptBhIXF+kwbm1cA4aYYc8XaClQAAIAAAACAAAAAgAEAAAAAAAAAAA==
lnbits  psbt Mainnet $PSBT

# Output 1: the payment. The address wraps after 40 characters.
lnbits  expect /psbt-review output 0 2          within 60s
wait    screen ~ "Output 1"                     within 5s
settle  300ms                                   within 5s
expect  region 0 42 240 8 ~ "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3"
expect  region 0 50 240 8 ~ "t4"
expect  screen ~ "60 000 sat"
png     lnbits-psbt-output.png
press   accept

# Output 2: the change, which the device recognises as the wallet's.
lnbits  expect /psbt-review output 1 2          within 30s
wait    screen ~ "Change Address:"              within 5s
settle  300ms                                   within 5s
expect  screen ~ "39 000 sat"
press   accept

lnbits  expect /psbt-review fee                 within 30s
wait    screen ~ "Fee: 1 000 sat"               within 5s
settle  300ms                                   within 5s
press   accept

lnbits  expect /psbt-commit 1                   within 30s
lnbits  send /sign
lnbits  expect /psbt-review sign                within 30s
wait    screen ~ "Confirm signing"              within 5s
settle  300ms                                   within 5s
press   accept

lnbits  expect /sign 1                          within 60s
env     SIGNED $LNBITS
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
wait    screen ~ "Signed inputs:"               within 5s
