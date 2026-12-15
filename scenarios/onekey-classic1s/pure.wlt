# OneKey Classic 1S Pure: the 1S's board without its battery, on the 1S's
# own release.
#
# The firmware tells the two apart by its BLE co-processor's hardware
# version: 984 is a Pure (*from the image's code*; docs/wallets/onekey.md,
# *Classic 1S Pure*). With "abandon x11 about" restored, Settings, "About
# Device", "Device Info" names the model; in the menus the status bar keeps
# no room for a battery (on the 1S the battery sits between the lock and
# the charging bolt; the Pure draws none, and its co-processor model
# reports none).

include recover-abandon.inc
# After the include, whose `model onekey-classic1s` it replaces (the last
# header wins).
model   onekey-classic1s-pure

trezor  send   GetFeatures
trezor  expect Features initialized=true within 10s
# The menus, read line by line: a whole-screen read fails on them, since
# the scroll bar down the right edge joins every line into one. The
# selected item is drawn inverted: General at the top of Settings; About
# Device, two down, in the middle row where a fourth item (Security Key,
# the full builds from 3.14.0) scrolls the list, the third row where
# Settings has three (the Bitcoin-only builds, 3.11.0-3.12.1); About
# Device's first item, Device Info, at its top.
press   ok
wait    region 1 10 120 8 ~ "General"       within 10s
png     pure-settings.png
press   down
press   down
repeat  20
  break if region 1 20 120 9 ~ "About Device"
  break if region 1 31 120 9 ~ "About Device"
  run   500ms
end
press   ok
wait    region 1 10 120 8 ~ "Device Info"   within 10s
press   ok
wait    region 0 8 124 9 ~ "MODEL:"         within 10s
expect  region 0 17 124 10 ~ "OneKey Classic 1S Pure"
png     pure-device-info.png
