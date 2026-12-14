# Trezor Safe 7: sign a Bitcoin transaction over THP.
#
# After the restore (recover-abandon.inc), on its session: one input of
# 100000 sats to the first receive address, 90000 to a recipient and 9000
# back to the change address (wltemu answers each TxRequest from that
# transaction, `trezor sign-tx`). The device shows the recipient
# ("Recipient #1", Continue), the amount (0.0009 BTC, Confirm), then the
# total and the fee (0.00091 and 0.00001 BTC), held to sign. The signed
# transaction is checked by wltemu: it spends the input and pays the
# recipient.

include recover-abandon.inc
trezor  send   GetAddress address_n=m/84h/0h/0h/0/0 script_type=SPENDWITNESS
trezor  expect Address within 30s
capture IN trezor address
env     TO bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g
trezor  sign-tx in m/84h/0h/0h/0/0 $IN 100000 out $TO 90000 change m/84h/0h/0h/1/0 9000
wait    screen ~ "Recipient" within 60s
settle  500ms               within 30s
expect  screen ~ "erkf9g"                # the address's last line
png     sign-btc-recipient.png
touch   190 475 100ms                    # Continue
wait    screen ~ "0.0009 BTC" within 30s
settle  500ms               within 30s
png     sign-btc-amount.png
touch   240 475 100ms                    # Confirm
wait    screen ~ "0.00091 BTC" within 60s
settle  500ms               within 30s
expect  screen ~ "0.00001 BTC"
png     sign-btc-total.png
touch   190 475 3000ms                   # Hold to sign
trezor  expect TxRequest request_type=TXFINISHED within 60s
capture TX trezor signed_tx
btc     tx $TX spends $IN 100000 pays $TO 90000
