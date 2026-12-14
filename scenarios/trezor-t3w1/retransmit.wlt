# Trezor Safe 7: THP's retransmissions, both ways.
#
# THP acknowledges every message (an alternating-bit protocol: each
# message carries its sender's sequence bit, each ACK the bit it takes).
# Here ACKs are lost on purpose (`trezor drop`), so each side has to send
# again (docs/wallets/trezor.md, *Safe 7: THP*, "Busy and retransmission"):
#
# - the host's ACK of Features is lost: the device, no ACK come, sends
#   Features again; the host takes it once, acknowledges the copy and
#   drops it (`ThpRetransmission by=device`);
# - the device's ACK of GetFeatures is lost: the host sends GetFeatures
#   again (at once, as if its timer had run out), so the copy reaches the
#   device before its answer (`ThpRetransmission by=host`); the device
#   drops the copy, Features comes once and stands for the lost ACK, and
#   the channel goes on with the next messages.

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

include home.inc
include pair.inc
trezor  drop   host-ack 1
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s
trezor  expect ThpRetransmission by=device within 20s
trezor  drop   device-ack 1
trezor  send   GetFeatures
trezor  expect ThpRetransmission by=host within 20s
trezor  expect Features initialized=false within 20s
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s
trezor  send   ThpCreateNewSession
trezor  expect Failure code=NotInitialized within 20s
