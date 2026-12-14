# Trezor Safe 7: a passphrase wallet over THP.
#
# After the restore (recover-abandon.inc): passphrase protection turned on
# (ApplySettings, "Turn on passphrase protection?" confirmed on the
# device). Under THP the passphrase comes with a new session
# (ThpCreateNewSession passphrase=TREZOR): the device says "The next screen
# shows your passphrase.", shows it ("Show passphrase"), and takes it
# with "Confirm passphrase". The address of that session is checked by
# wltemu's BIP-39/32 with the passphrase "TREZOR".

include recover-abandon.inc
trezor  send   ApplySettings use_passphrase=true
wait    screen ~ "passphrase" within 30s
settle  500ms               within 30s
png     passphrase-on.png
touch   190 475 100ms                    # Confirm
trezor  expect Success within 30s
trezor  send   ThpCreateNewSession passphrase=TREZOR
wait    screen ~ "next screen" within 30s
settle  500ms               within 30s
png     passphrase-next.png
touch   190 475 100ms                    # Show passphrase
wait    screen ~ "TREZOR" within 30s
settle  500ms               within 30s
png     passphrase-shown.png
touch   190 475 100ms                    # Confirm passphrase
trezor  expect Success within 30s
trezor  send   GetFeatures
trezor  expect Features passphrase_protection=true within 30s
trezor  send   GetAddress address_n=m/84h/0h/0h/0/0 script_type=SPENDWITNESS
trezor  expect Address within 30s
capture ADDR trezor address
btc     address "$MNEMONIC" m/84h/0h/0h/0/0 $ADDR passphrase TREZOR
