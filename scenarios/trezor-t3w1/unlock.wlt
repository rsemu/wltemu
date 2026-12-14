# Trezor Safe 7: a PIN-protected device unlocked during the THP handshake.
#
# After the restore (recover-abandon.inc): ChangePin sets the PIN 1234 ("A
# PIN will be required to access this device." Continue, "Enter new PIN",
# "Re-enter new PIN", "PIN setup completed." Close), typed on the keypad
# whose digits are shuffled each time (pin.inc reads each off the screen).
# LockDevice locks it. A new connection whose handshake does not ask to
# unlock is refused: `ThpTransportError code=5`, device locked (the image's
# `received_message_handler.py`, `_check_unlocked`). With "try to unlock"
# set (`trezor start thp unlock`, bit 0 of the handshake's first payload)
# the device asks "Enter PIN" (10 tries left) instead, and the handshake
# completes once it is entered, with the pairing credential: no pairing
# again (docs/wallets/trezor.md, *Safe 7: THP*). Then the wallet answers:
# Features says unlocked, and a new session gives the seed's address.

include recover-abandon.inc
env     PIN "1234"
trezor  send   ChangePin
wait    screen ~ "required to access" within 30s
settle  500ms               within 10s
png     pin-intro.png
touch   190 475 100ms                    # Continue
wait    screen ~ "Enter new PIN" within 30s
settle  500ms               within 10s
include pin.inc
png     pin-typed.png
touch   312 453 100ms                    # the check mark
wait    screen ~ "Re-enter new PIN" within 30s
settle  500ms               within 10s
include pin.inc
touch   312 453 100ms
wait    screen ~ "setup" within 20s
settle  500ms               within 10s
touch   190 475 100ms                    # Close
trezor  expect Success within 30s
trezor  send   LockDevice
trezor  expect Success within 30s

# A new connection that does not ask to unlock: refused.
trezor  start  thp
trezor  expect ThpTransportError code=5 within 30s

# Asking to unlock: the PIN, then the handshake completes.
trezor  start  thp unlock
wait    screen ~ "Enter PIN" within 30s
settle  500ms               within 10s
png     pin-unlock.png
include pin.inc
touch   312 453 100ms
trezor  expect ThpHandshakeCompletion credential=true trezor_static=true within 60s
trezor  send   ThpEndRequest
trezor  expect ThpEndResponse within 30s
trezor  send   GetFeatures
trezor  expect Features pin_protection=true unlocked=true within 30s
trezor  send   ThpCreateNewSession
trezor  expect Success within 60s
trezor  send   GetAddress address_n=m/84h/0h/0h/0/0 script_type=SPENDWITNESS
trezor  expect Address address=bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu within 60s
settle  1s                  within 10s
png     unlocked.png
