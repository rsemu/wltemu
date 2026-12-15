# LNbits hardware wallet (Bowser) on the LILYGO T-Display: the first screen
# of a freshly written flash, and the pairing window after it.
#
# The first screen is the SHA-256 of the running app image, computed by the
# device over its app partition (`esp_partition_get_sha256`), in four lines
# of 16 hex digits under "Firmware v<version> SHA-256": the value the
# release publishes as ESP_IMAGE_SHA256.txt (3927847b... for 0.8.3; the
# scenario logs the hash it read). The accept button takes it; the pairing
# window then counts down on "Bowser Wallet N" / "Open for pairing" with
# the version and the board target under it ("Bowser HWW N" before 0.8.1,
# "Bowser Wallet N" from it).
#
#   wltemu script scenarios/lnbits-tdisplay/first-screen.wlt

model   lnbits-tdisplay
image   fw:0.8.3
font    lnbits-tdisplay.glyphs

wait    region 0 0 240 12 ~ "SHA-256"           within 20s
expect  region 0 0 240 12 ~ "Firmware v"
settle  500ms                                   within 5s
capture HASH region 0 10 240 66 nospace
show
png     lnbits-first-screen.png
expect  screen ~ "Compare with release"

press   accept
wait    screen ~ "Open for pairing"             within 5s
expect  screen ~ "Bowser"
png     lnbits-pairing-window.png

# A device with no wallet answers a ping with `/new`, then its id.
lnbits  send /ping wltemu
lnbits  expect /ping 0                          within 5s
wait    screen ~ "Contacted by"                 within 5s
