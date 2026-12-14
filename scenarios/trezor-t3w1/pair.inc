# THP: a channel, the handshake, and pairing by code entry, as a host
# application pairs with a Safe 7 (docs/wallets/trezor.md, *Safe 7: THP*).
# The device asks whether to allow the host ("Allow wltemu on wltemu to
# pair with this Trezor?"), tapped Confirm; the host picks code entry; the
# device commits to a secret, takes the host's challenge and shows a
# six-digit code, which the scenario reads off the screen as a user would
# type it into the host; CPace over the code; the device reveals its
# secret and the host checks it opens the commitment and gives that code
# (`verified=true`). Then a pairing credential, and the end of pairing:
# the channel takes every message from here on, on session 0 (seedless)
# until `ThpCreateNewSession` opens one.
trezor  start thp
trezor  expect ThpHandshakeCompletion state=0 within 20s   # not paired
trezor  send   ThpPairingRequest host_name=wltemu app_name=wltemu
wait    screen ~ "pair with" within 20s
settle  500ms               within 10s
png     pair-request.png
touch   240 475 100ms                    # Confirm
trezor  expect ThpPairingRequestApproved within 10s
trezor  send   ThpSelectMethod selected_pairing_method=2   # code entry
trezor  expect ThpCodeEntryCpaceTrezor within 20s
wait    screen ~ "security code" within 10s
settle  500ms               within 10s
png     pair-code.png
capture CODE region 20 280 340 64
trezor  code   $CODE
trezor  expect ThpCodeEntrySecret verified=true within 20s
trezor  send   ThpCredentialRequest
trezor  expect ThpCredentialResponse within 20s
trezor  send   ThpEndRequest
trezor  expect ThpEndResponse within 20s
checkpoint paired
