# LNbits hardware wallet (Bowser) on the LILYGO T-Display: from a freshly
# written flash to an encrypted serial session.
#
# At its first boot the device shows the SHA-256 of its app image and waits
# for the accept button (GPIO 0); the pairing window (10 s) opens after it,
# on "Bowser Wallet N" / "Open for pairing". A press is only taken once the
# prompt has armed its input (all keys up for 30 ms), so the screen settles
# first. `lnbits pair` then pairs; the device shows the code of the shared
# secret, which must be the host's.

model   lnbits-tdisplay
image   fw:0.8.3
font    lnbits-tdisplay.glyphs

wait    region 0 0 240 12 ~ "SHA-256"           within 20s
settle  500ms                                   within 5s
press   accept
wait    screen ~ "Open for pairing"             within 5s

lnbits  send /ping wltemu
lnbits  expect /ping 0                          within 5s
lnbits  pair
wait    screen ~ "Code: $LNBITS"                within 5s
