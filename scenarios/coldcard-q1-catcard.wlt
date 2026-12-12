# CatCard 7.0.0-beta1 on the Coldcard Q board (the 1.5.3Q factory
# bootloader), from reset to a wallet: "No PIN set" at 60 s, PIN 12-3456
# chosen (the anti-phishing words for 12 are "carry vast", as stock shows
# them: both come from SE1), confirmed, "Setting PIN", the login; New
# wallet -> 12 words -> "Create wallet?" -> the entropy screens -> "Add
# your own?" (device only) -> "Entropy OK" -> the words, read off the LCD
# left of the noise art (x < 250) and checked as BIP-39 -> the quiz,
# answered with `nth` from them -> "Wallet created" -> the menu, whose
# status bar names the wallet: its fingerprint is the words'
# (checkpoint `catcard-q1-wallet`).
#
# Then the wallet as a computer's (CatCard docs/USB.md, "The encrypted
# channel", "Host-wallet commands"), as on the Mk3: paired over USB, the
# code read off the LCD and compared with the host's; HostAddresses
# answered on the device, its keys and first address the words'; the sign
# blob for coldcard-q1-catcard-unsigned.psbt (tests/coldcard_q1.rs makes
# it from these words) reviewed and approved, the signed PSBT and the
# transaction verified. And the same PSBT from the microSD card (Sign ->
# From SD -> SD card A): the review read line by line, signed, shown back
# as a BBQr code read off the LCD and verified, then SIGNED.PSB and
# FINAL.TXN taken off the card and verified.
#
# The C011 GPU stays blank: CatCard never programs it, and its own sweep
# under a blocking call means it never asks the C011 for its activity bar
# (docs/wallets/coldcard.md, "CatCard on the Q board"). Read with
# catcard-q1.glyphs (space 8).
#
#   wltemu script scenarios/coldcard-q1-catcard.wlt --out /tmp/catcard-q1 \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-q1
font       catcard-q1.glyphs
image      fw:7.0.0-beta1
bootloader fw:1.5.3Q:factory

run     60s
wait    screen ~ "No PIN set"                   within 30s
checkpoint catcard-q1-no-pin

press   enter
wait    screen ~ "New PIN prefix"               within 10s
type    12
press   enter
wait    screen ~ "the ones you know"            within 20s
press   enter
wait    screen ~ "New PIN suffix"               within 10s
type    3456
press   enter
wait    screen ~ "Repeat prefix"                within 20s
type    12
press   enter
run     2s
repeat 1
  break if screen ~ "Repeat suffix"
  press enter
end
wait    screen ~ "Repeat suffix"                within 20s
type    3456
press   enter
wait    screen ~ "PIN prefix"                   within 120s
run     1s
type    12
press   enter
wait    screen ~ "must be yours"                within 20s
type    3456
press   enter
wait    screen ~ "Scan QR"                      within 30s
run     1s
checkpoint catcard-q1-pin
press   enter
wait    screen ~ "how many words?"              within 10s
press   down
run     1s
press   enter
wait    screen ~ "Create wallet?"               within 10s
press   enter
wait    screen ~ "Add your own?"                within 60s
repeat 5
  run   1s
  press enter
  run   1s
  break if screen !~ "Add your own?"
end
wait    screen ~ "Entropy OK"                   within 30s
run     1s
press   enter
wait    region 0 14 250 226 ~ "Write these down"   within 10s
run     1s
# The words, one line each ("N word") left of the noise art (x < 250),
# 22 rows apart; one down scrolls a line.
press   down
run     1s
capture W9 region 0 35 250 192 words
png     catcard-q1-words.png
press   down
run     500ms
press   down
run     500ms
press   down
run     500ms
press   down
run     1s
# The end of the list: words 10 to 12 on its last three lines.
expect  region 0 14 250 226 ~ "12 "
capture W3 region 0 175 250 65 words
env     WORDS "$W9 $W3"
btc     mnemonic "$WORDS" count 12
press   enter
wait    region 0 14 250 226 ~ "Which is word"     within 20s
png     catcard-q1-quiz.png
repeat 12
  break if region 0 14 250 226 !~ "Which is word"
  run   1s
  capture T region 0 14 250 30
  nth   W "$WORDS" "$T"
  repeat 1
    break if region 0 14 250 226 !~ "1 $W"
    press 1
    run   3s
  end
  repeat 1
    break if region 0 14 250 226 !~ "2 $W"
    press 2
    run   3s
  end
  repeat 1
    break if region 0 14 250 226 !~ "3 $W"
    press 3
    run   3s
  end
end
wait    screen ~ "Wallet created"                within 20s
png     catcard-q1-wallet-created.png
repeat 5
  run   1s
  press enter
  run   1s
  break if screen !~ "Wallet created"
end
wait    screen ~ "Addresses"                     within 20s
# The status bar names the wallet: its master fingerprint, first on the
# screen's first line (read on the whole frame; a region of the bar alone
# binarises against the bar and reads its dim key hints instead).
run     1s
capture BAR screen line 0
prefix  XFP "$BAR" 8
btc     fingerprint "$WORDS" "$XFP"
png     catcard-q1-menu.png
checkpoint catcard-q1-wallet

# USB: CatCard's paired channel, as on the Mk3 (coldcard-mk3-catcard-pair.wlt):
# the code on the LCD is the host's, accepted on the device.
catcard pair within 5s
capture CODE catcard code
wait    screen ~ "$CODE"                         within 10s
png     catcard-q1-pair.png
press   enter
run     1s
catcard confirm within 10s
catcard send   Identify
catcard expect Ok 0200 within 5s
catcard send   HostInfo
catcard expect Ok 01 within 5s
capture INFO catcard payload

# The wallet's addresses, shared.
catcard send   HostAddresses
catcard expect Ok within 5s
wait    screen ~ "addresses. Share?"            within 20s
png     catcard-q1-share.png
press   enter
wait    screen ~ "empty is account 0"           within 20s
png     catcard-q1-account.png
press   enter
wait    region 28 50 250 180 ~ "Ethereum"       within 20s
png     catcard-q1-chains.png
repeat  12
  press down
  run   300ms
end
run     1s
png     catcard-q1-chains-end.png
press   enter
wait    screen ~ "Share these?"                 within 20s
press   enter
catcard result within 300s
wait    screen ~ "Sent back"                    within 20s
png     catcard-q1-sent.png
capture XFP2 catcard xfp
btc     fingerprint "$WORDS" "$XFP2"
capture XPUB catcard xpub:p2wpkh
btc     xpub "$WORDS" m/84h/0h/0h "$XPUB"
capture ADDR0 catcard address:p2wpkh
btc     address "$WORDS" m/84h/0h/0h/0/0 "$ADDR0"
capture XPUB86 catcard xpub:p2tr
btc     xpub "$WORDS" m/86h/0h/0h "$XPUB86"
press   enter
run     2s

# A transaction over the channel: the sign blob for
# coldcard-q1-catcard-unsigned.psbt (made from the words by
# wltemu::drive::btc::psbt::unsigned; tests/coldcard_q1.rs keeps it so).
catcard sign   btc coldcard-q1-catcard-unsigned.psbt m/84h/0h/0h/0/0
wait    screen ~ "Bitcoin transaction"          within 20s
png     catcard-q1-host-sign.png
press   enter
wait    screen ~ "0.00060000 BTC"               within 60s
png     catcard-q1-host-review.png
repeat  20
  break if screen ~ "Sent back"
  press enter
  run   2s
end
catcard result within 120s
capture SIGNED catcard psbt
btc     psbt "$SIGNED" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
capture TX catcard tx
btc     tx "$TX" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
press   enter
run     2s
png     catcard-q1-after-host.png

# The same transaction from the microSD card: the Sign tile (the grid's
# first), From SD (under Scan), "which storage?" -> SD card A (top). One
# PSBT on the card, so no picker: "stretching the seed", then the review,
# every line of it read, and ENTER signs.
card    put unsigned.psbt coldcard-q1-catcard-unsigned.psbt
run     2s
press   enter
run     2s
press   down
run     500ms
png     catcard-q1-sign-menu.png
press   enter
wait    region 0 66 320 18 ~ "SD card B (bottom)"  within 20s
png     catcard-q1-from-sd.png
press   enter
wait    screen ~ "Sign transaction"              within 60s
wait    screen ~ "ENTER sign CANCEL cancel"      within 20s
expect  screen ~ "Sending 0.00060000 BTC"
expect  screen ~ "Fee 0.00001000 BTC (1%)"
expect  screen ~ "1 of 1 inputs ours"
expect  screen ~ "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
expect  screen ~ "change 0.00039000 BTC"
png     catcard-q1-sd-review.png
repeat  5
  run   1s
  press enter
  run   2s
  break if screen !~ "ENTER sign CANCEL cancel"
end
# "Signed / show it as QR": BBQr, read off the LCD (the parts joined and
# inflated: a PSBT, in Base64), checked as the others are.
wait    screen ~ "show it as QR"                 within 60s
png     catcard-q1-sd-signed.png
press   enter
capture QRPSBT qr parts within 60s
png     catcard-q1-sd-qr.png
btc     psbt "$QRPSBT" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
press   cancel
run     2s
png     catcard-q1-sd-after-qr.png
press   cancel
run     2s
png     catcard-q1-sd-done.png
# On the card: the signed PSBT and the finished transaction (hex).
card    expect SIGNED.PSB                        within 10s
card    get SIGNED.PSB catcard-q1-signed.psbt
card    get FINAL.TXN catcard-q1-final.txn
host    run base64 -w0 "$WLT_OUT/catcard-q1-signed.psbt"
capture CARDPSBT host output
btc     psbt "$CARDPSBT" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
host    run cat "$WLT_OUT/catcard-q1-final.txn"
capture CARDTX host output
btc     tx "$CARDTX" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
diag
