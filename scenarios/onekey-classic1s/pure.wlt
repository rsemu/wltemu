# OneKey Classic 1S Pure: the 1S's board without its battery, on the 1S's
# own release.
#
# The firmware tells the two apart by its BLE co-processor's hardware
# version: 984 is a Pure (*from the image's code*; docs/wallets/onekey.md,
# *Classic 1S Pure*). With "abandon x11 about" restored, Settings, "About
# Device", "Device Info" names the model; in the menus the status bar keeps
# no room for a battery (on the 1S the lock and the plug icons sit apart,
# the battery's place between them, empty: the co-processor model reports
# no level).

include recover-abandon.inc
# After the include, whose `model onekey-classic1s` it replaces (the last
# header wins).
model   onekey-classic1s-pure

trezor  send   GetFeatures
trezor  expect Features initialized=true within 10s
# 3.21.0's menu typeface is not in the glyph font: the menus are walked
# blind, and checked by the page they lead to. Settings (General,
# Security, About Device, ...), the third item; About Device's first,
# Device Info.
press   ok
run     1s
png     pure-settings.png
press   down
press   down
press   ok
run     1s
press   ok
# "MODEL: OneKey Classic 1S Pure" (the capitals are not in the glyph font).
wait    screen ~ "S Pure" within 10s
png     pure-device-info.png
