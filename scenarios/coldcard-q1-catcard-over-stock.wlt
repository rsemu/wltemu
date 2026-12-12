# CatCard installed over stock firmware on the Coldcard Q, as a person
# does it (hw-reference install-and-usb-transport.md, "Advanced -> Upgrade
# Firmware -> From SD Card"): a unit that left the factory under stock
# 1.5.3Q, so its STM32C011 GPU holds the stock application, its SE1 the
# stock PIN, and SE slot 14 a blessed world check.
#
# - factory.inc and pin.inc as in scenarios/coldcard-q1/ (the factory
#   flow programs the C011 and bags the unit; PIN 12-3456), checkpoint
#   `q1-blank`;
# - CatCard 7.0.0-beta1's Q build (from the firmware cache) put on the
#   card; Advanced/Tools -> Upgrade Firmware -> From MicroSD, the file
#   picked, stock's "WARNING / This code was signed by an EXTERNAL
#   CONTRIBUTOR and not Coinkite ... Install this new firmware? / 7.0.0b1
#   2026-11-13" read to its end and accepted;
# - stock stages it and the bootloader installs it ("Danger! Custom!",
#   the progress bar), then CatCard asks for its PIN: `Identify` in the
#   clear says "q1", "7.0.0b1", locked (00) and not blank: CatCard sees the
#   PIN stock set. The genuine light reads green (the install went through
#   gate 18/7, which writes the new image's world check to SE slot 14:
#   coldcard-emu docs/BOOTLOADER.md, citing install-and-usb-transport.md
#   §2b);
# - the stock PIN 12-3456 typed on CatCard's login ("Logging in...", with
#   CatCard's own sweep along the bottom) opens its menu (no wallet: the
#   stock unit had none), `Identify` unlocked (01); CatCard's log (`catcard
#   log`) says "pin: unlocked" and has no "gpu:" line: the C011 runs the
#   stock application (`gpu=app`) and CatCard never spoke to it, because
#   its own sweep started (docs/wallets/coldcard.md, "CatCard on the Q
#   board").
#
# Read with the stock Q font (`coldcard-q1.glyphs`) up to the install; a
# scenario has one font, so CatCard's screens are checked over USB and in
# the PNGs rather than read.
#
#   wltemu script scenarios/coldcard-q1-catcard-over-stock.wlt --out /tmp/catcard-q1-over-stock \
#       [--prefix-state ~/.cache/wltemu/prefix]

model   coldcard-q1
image   fw:1.5.3Q:factory
font    coldcard-q1.glyphs

include coldcard-q1/factory.inc
include coldcard-q1/pin.inc
checkpoint q1-blank

card    put catcard-q1-7.0.0-beta1.dfu fw:7.0.0-beta1
run     2s
press   down
run     300ms
press   down
run     300ms
press   down
run     300ms
press   down
run     300ms
press   down
run     300ms
run     500ms
press   enter
wait    region 0 16 310 224 ~ "Temporary Seed"       within 10s
run     1s
png     os-advanced.png
press   down
run     300ms
press   down
run     300ms
run     500ms
press   enter
run     2s
png     os-upgrade-menu.png
expect  region 0 16 310 224 ~ "From MicroSD"
press   down
run     300ms
run     500ms
press   enter
run     3s
png     os-picker.png
expect  region 0 16 320 30 ~ "7.0.0-beta1.dfu"
press   enter
wait    region 0 16 310 224 ~ "EXTERNAL CONTRIBUTOR"  within 30s
wait    region 0 16 310 224 ~ "7.0.0b1"                within 10s
png     os-warning.png
repeat  6
  press down
  run   300ms
end
run     1s
png     os-warning-end.png
press   enter
run     5s
png     os-install-1.png
run     10s
png     os-install-2.png
run     20s
png     os-install-3.png
diag
catcard clear  Identify
catcard expect Ok 020000 within 5s
run     1s
type    12
press   enter
run     4s
png     os-catcard-words.png
type    3456
press   enter
run     500ms
png     os-catcard-login-1.png
run     500ms
png     os-catcard-login-2.png
run     1s
png     os-catcard-login-3.png
run     15s
png     os-catcard-menu.png
catcard clear  Identify
catcard expect Ok 020001 within 5s
# CatCard's log: the login went through, and nothing asked the GPU.
catcard log
capture LOG catcard log
host    run printf '%s' "$LOG" | grep -q "pin: unlocked"
host    run ! printf '%s' "$LOG" | grep -q "gpu:"
diag
