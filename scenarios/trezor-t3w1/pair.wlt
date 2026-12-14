# Trezor Safe 7: pairing a host over THP, then a first message.
#
# The Safe 7 speaks only the Trezor Host Protocol (docs/wallets/trezor.md,
# *Safe 7: THP*); wltemu is the host. From the home screen: a channel, the
# Noise handshake, and code-entry pairing (pair.inc), the code read off the
# screen. Then GetFeatures on the seedless session: a new device,
# `initialized=false`; a new session is refused until it has a seed.

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

include home.inc
include pair.inc
trezor  send   GetFeatures
trezor  expect Features initialized=false model="Safe 7" within 20s
trezor  send   ThpCreateNewSession
trezor  expect Failure code=NotInitialized within 20s
settle  1s                  within 10s
png     paired.png
