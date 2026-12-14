# Trezor Safe 7: sign a message over THP.
#
# After the restore (recover-abandon.inc), on its session: SignMessage
# with the legacy address m/44h/0h/0h/0/0. The device shows the signing
# address ("Signing address", Continue), then the message ("Confirm
# message", wrapped in its monospace face), held to confirm. The signature
# is verified by wltemu against the address and the message.

include recover-abandon.inc
env     MSG "wltemu: real firmware, emulated hardware"
env     FROM 1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA
trezor  send SignMessage address_n=m/44h/0h/0h/0/0 "message=$MSG" script_type=SPENDADDRESS
wait    screen ~ "Signing address" within 60s
settle  500ms               within 30s
expect  screen ~ "5qGfpUsXKYYWeabA"      # the address's second line
png     sign-message-address.png
touch   190 475 100ms                    # Continue
wait    screen ~ "emulated" within 30s
settle  500ms               within 30s
expect  screen ~ "Confirm message"
png     sign-message-text.png
touch   190 475 3000ms                   # Hold to confirm
trezor  expect MessageSignature address=$FROM within 30s
capture SIG trezor signature:base64
btc     message $FROM $SIG "$MSG"
