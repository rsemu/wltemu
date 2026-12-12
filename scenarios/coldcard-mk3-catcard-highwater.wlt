# CatCard's anti-downgrade mark on the Mk3 board, and the stock
# bootloader holding to it.
#
# The wallet is coldcard-mk3-catcard-usb.wlt's (coldcard-mk3-catcard-
# wallet.inc and its checkpoint): CatCard 7.0.0-beta1 on the v3.0.6
# bootloader, PIN 12-3456, "Mstr [5DB1E991]". Then:
#
# 1. Settings -> Danger zone -> Set High-Water (CatCard
#    crates/catcard-fw/src/identity.rs `set_high_water`; hw-reference
#    bootloader-callgate-abi.md, gate 21: 0 min-ver, 1 check, 2 record):
#    "IRREVERSIBLE: every older firmware, stock included, is refused by
#    this device forever", "now none recorded", "-> 2026-11-13 13:39"
#    (beta1's build time), read to its end and confirmed, "Really set
#    it?", "Last chance", then "High-water set / 2026-11-13 13:39": the
#    bootloader has recorded the mark in the OTP area;
# 2. alpha5 offered deflated (`catcard upgrade ... packed`, as in
#    coldcard-mk3-catcard-downgrade.wlt): CatCard asks the bootloader
#    (gate 21/1) and the offer says "WILL BE REFUSED: older / than this
#    device allows" (session.rs `show_offer`). Accepted anyway: the
#    device reboots, and the bootloader, checking the staged image's
#    timestamp against the mark, refuses it: "Downgrade?" on the OLED, and
#    the unit stays there (USB detached);
# 3. power cycled: the bootloader's red-light warning, then beta1 again
#    (the refused image never reached the main flash), locked; the PIN
#    opens the same wallet;
# 4. the mark outlived the power cycle: the same offer says "WILL BE
#    REFUSED" again, and this time the person declines (x): Declined.
#
#   wltemu script scenarios/coldcard-mk3-catcard-highwater.wlt --out /tmp/catcard-highwater \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-mk3
font       catcard-mk3.glyphs
image      fw:7.0.0-beta1
bootloader fw:3.0.6

include coldcard-mk3-catcard-wallet.inc

# "Wallet created": OK, the home menu.
press   ok
run     3s
png     hw-home.png
menu-pick "Settings" region 0 0 122 64
run     2s
png     hw-settings.png
menu-pick "Danger zone" region 0 0 122 64
run     2s
png     hw-danger.png
menu-pick "Set High-Water" region 0 0 122 64
run     2s
png     hw-ask.png
expect  region 0 0 122 64 ~ "now none recorded"
expect  region 0 0 122 64 ~ "-> 2026-11-13 13:39"
repeat  8
  break if region 0 0 122 64 ~ "Really set it?"
  press ok
  run   2s
end
png     hw-really.png
press   ok
wait    region 0 0 122 64 ~ "Last chance"          within 10s
press   ok
wait    region 0 0 122 64 ~ "High-water set"       within 30s
png     hw-set.png
expect  region 0 0 122 64 ~ "2026-11-13 13:39"
press   ok
run     2s

catcard upgrade fw:7.0.0-alpha5 packed within 120s
wait    region 0 0 122 64 ~ "Install firmware?"     within 10s
png     hw-offer.png
expect  region 0 0 122 64 ~ "WILL BE REFUSED: older"
expect  region 0 0 122 64 ~ "than this device allows"
press   ok
wait    screen ~ "Downgrade?"                       within 60s
png     hw-downgrade.png
diag
run     30s
expect  screen ~ "Downgrade?"
power   cycle
wait    screen ~ "Danger! Caution!"                 within 30s
wait    region 0 0 122 64 ~ "PIN prefix"            within 90s
png     hw-beta1-again.png
catcard clear  Identify
catcard expect Ok 020000d2036d6b3307372e302e306231 within 5s
type 12
run 500ms
press ok
run 3s
press ok
run 2s
type 3456
run 500ms
press ok
run 10s
wait    region 0 0 122 15 ~ "Mstr [5DB1E991]"       within 10s
catcard clear  Identify
catcard expect Ok 020001d2036d6b3307372e302e306231 within 5s

# The mark outlived the power cycle: the same offer is refused again,
# and this time declined on the device.
catcard upgrade fw:7.0.0-alpha5 packed within 120s
wait    region 0 0 122 64 ~ "WILL BE REFUSED: older" within 10s
press   x
catcard expect clear Declined within 10s
