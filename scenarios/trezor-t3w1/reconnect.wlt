# Trezor Safe 7: connecting again with a pairing credential, and
# autoconnect.
#
# Pairing (pair.inc) ends with a credential the device issues for this host
# (`ThpCredentialResponse`); the session keeps it and presents it in the
# next handshake (`ThpHandshakeCompletionReqNoisePayload`). The device
# checks it against its own key (an HMAC under a key derived from its
# device secret: the image's `apps/thp/credential_manager.py`) and answers
# "paired": no pairing dialog, no code (docs/wallets/trezor.md, *Safe 7:
# THP*, "Connecting again"). The device's static key, sent masked in every
# handshake, is checked against the one the credential came with
# (`trezor_static=true`).
#
# 1. The host application starts again (a new channel, same boot): the
#    device still holds the old open channel for this host and answers
#    "paired, autoconnect" (2): the end of pairing goes through without a
#    question. The device was busy on the old channel and answers the first
#    message "transport busy" (`ThpTransportBusy` in the log); the host
#    sends it again a second later.
# 2. Unplugged and plugged in again: "paired" (1); the device asks "Allow
#    wltemu on wltemu to connect with this Trezor?" (Confirm). The host asks
#    for an autoconnect credential: "...to connect automatically to this
#    Trezor?" (Confirm).
# 3. Replugged again, the autoconnect credential: "paired" (1), and the
#    connection is made without a question.

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

include home.inc
include pair.inc
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s

# 1. A new connection in the same boot.
trezor  start thp
trezor  expect ThpHandshakeCompletion state=2 credential=true trezor_static=true within 30s
trezor  send   ThpEndRequest
trezor  expect ThpEndResponse within 20s
expect  screen !~ "connect"
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s

# 2. Replugged: asked to connect, then an autoconnect credential.
replug
include home.inc
trezor  start thp
trezor  expect ThpHandshakeCompletion state=1 credential=true trezor_static=true within 30s
trezor  send   ThpCredentialRequest autoconnect=true
wait    screen ~ "with this Trezor?" within 20s
settle  500ms               within 10s
png     connect.png
touch   240 475 100ms                    # Confirm
wait    screen ~ "automatically" within 20s
settle  500ms               within 10s
png     autoconnect.png
touch   240 475 100ms                    # Confirm
trezor  expect ThpCredentialResponse within 20s
trezor  send   ThpEndRequest
trezor  expect ThpEndResponse within 20s
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s

# 3. Replugged again: the autoconnect credential connects without a question.
replug
include home.inc
trezor  start thp
trezor  expect ThpHandshakeCompletion state=1 credential=true trezor_static=true within 30s
trezor  send   ThpEndRequest
trezor  expect ThpEndResponse within 20s
expect  screen !~ "connect"
trezor  send   GetFeatures
trezor  expect Features initialized=false within 20s
settle  1s                  within 10s
png     reconnected.png
