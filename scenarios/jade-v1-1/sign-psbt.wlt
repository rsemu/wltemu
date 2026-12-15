# Jade v1.1: sign a PSBT over USB. "abandon x11 about" restored as a
# temporary signer (`restore-abandon.inc`), then Jade's CBOR RPC on its
# serial link: `auth_user`, and `sign_psbt` with the PSBT, which Jade
# shows for review before it signs.
#
# The PSBT is scenarios/coldcard-mk3/unsigned.psbt in Base64 (as Krux's
# scenarios use it): it spends 100 000 sat from the first BIP-84 address
# of "abandon x11 about", pays 60 000 to
# bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 and 39 000 back to the
# wallet's first change address, 1 000 fee. The signed PSBT Jade returns
# is finalized and checked as Bitcoin Core would (`btc psbt`).
#
#   wltemu script scenarios/jade-v1-1/sign-psbt.wlt

env     PREV left
env     NEXT right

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
png     jade-psbt-output.png
press   front
# "Sign Transaction" (1.0.42), "Send Transaction" before.
wait    screen ~ " Transaction"                within 10s
expect  screen ~ "Fee: 0.00001000 BTC"
press   right
settle  300ms                                  within 5s
press   front

jade    expect ok                              within 60s
env     SIGNED $JADE
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000

# Back on its home screen, the wallet's fingerprint is the mnemonic's.
wait    region 17 105 223 30 ~ "Active 73C5DA0A"   within 10s
btc     fingerprint "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" 73C5DA0A
