# Foundation Passport (Batch 2), v2.4.0: sign a PSBT over one QR code with
# the restored "abandon x11 about" (`abandon.inc`), as the Founder's
# `scenarios/passport/sign-qr-single.wlt` does: the whole PSBT as a single
# `crypto-psbt` UR (757 characters, a version 18 code, 89 x 89 modules),
# held up to the camera close enough to fill its view (`camera qr-close`),
# as a person holds a dense code; then the review, as `sign-qr.wlt`, and
# the signed PSBT read off the screen as the device animates it and checked
# independently (wltemu's btc steps, outscript).
#
#   wltemu script scenarios/passport-batch2/sign-qr-single.wlt --out DIR [--prefix-state DIR]

include abandon.inc

env     PSBT cHNidP8BAHECAAAAAT7lkRHJCb3ITrYM+ARjkBicJf2ZlFvwAz9ESeRQRPcvAAAAAAD9////AmDqAAAAAAAAFgAUdR526BmRltRUlBxF0bOjI/FDO9ZYmAAAAAAAABYAFD40mF3Kb93J+zaZQOTH2OKHP1KcAAAAAAABAFICAAAAAaZW4WZ0x8FycXbF2oglvbjJbtrnggK01BhuSrgqCyGhAAAAAAD/////AaCGAQAAAAAAFgAUwM681sPTyox13F7GLr5VMw75EOIAAAAAAQEfoIYBAAAAAAAWABTAzrzWw9PKjHXcXsYuvlUzDvkQ4iIGAzDVT9DdQgpuX402JPXzSCyuNQ951fB1O/W+75wtka88GHPF2gpUAACAAAAAgAAAAIAAAAAAAAAAAAAAIgIDAlMkiI5Cmrjj268feAJki5zQHptBhIXF+kwbm1cA4aYYc8XaClQAAIAAAACAAAAAgAEAAAAAAAAAAA==
qrparts PARTS ur 5000 $PSBT

# Account -> Sign with QR Code: the camera's viewfinder.
press   select
wait    region 10 55 220 235 ~ "Scanning"              within 10s
camera  qr-close $PARTS
wait    region 10 90 220 160 ~ "Destination"           within 30s
camera  none

# The output.
wait    region 10 90 220 160 ~ "Destination"           within 30s
settle  500ms                                          within 10s
expect  region 10 90 220 160 ~ "0.00060000 BTC"
capture D1 region 10 196 220 54 line 0 nospace
capture D2 region 10 196 220 54 line 1 nospace
capture D3 region 10 196 220 54 line 2 nospace
env     DEST $D1$D2$D3
png     passport-qr1-output.png
press   down
press   down
press   down
press   select
# The change: its amount, then its address.
wait    region 10 90 220 40 ~ "Change Amount"          within 10s
expect  region 10 90 220 40 ~ "0.00039000 BTC"
press   select
wait    region 10 90 220 160 ~ "Destination"           within 10s
expect  region 10 90 220 160 ~ "0.00039000 BTC"
press   down
press   down
press   down
press   select
# The fee.
wait    region 10 90 220 40 ~ "Network Fee"            within 10s
expect  region 10 90 220 40 ~ "0.00001000 BTC"
press   select
wait    region 10 55 220 235 ~ "Sign transaction"      within 10s
press   select

# The signed PSBT, as the device animates it.
capture SIGNED qr parts                                within 120s
png     passport-qr1-signed.png
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays $DEST 60000 bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el 39000
