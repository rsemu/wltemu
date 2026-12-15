# From the loaded wallet's home menu (`load-abandon.inc`): Address -> List
# Addresses -> Receive -> the first address's screen. Captures the address
# under its QR code as $A.

model   krux-yahboom
image   fw:26.11.0
font    krux-240x320.glyphs

touch   120 191
wait    screen ~ "List Addresses"         within 10s
settle  700ms                             within 10s
png     krux-touch-address-menu.png
touch   120 129
wait    screen ~ "Receive"                within 10s
settle  700ms                             within 10s
touch   120 67
wait    screen ~ "0. bc1q"                within 30s
settle  700ms                             within 10s
png     krux-touch-address-list.png
mark    screen
touch   120 39
wait    screen changed                    within 30s
settle  700ms                             within 10s
png     krux-touch-address.png
# The address under its QR code, in groups of four over two lines ("0."
# left out).
capture A1 region 30 254 210 18 nospace
capture A2 region 0 271 240 18 nospace
