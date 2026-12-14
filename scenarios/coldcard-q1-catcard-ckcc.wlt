# CatCard on the Coldcard Q board in ckcc mode (CatCard docs/USB.md, "USB
# modes: Off, ckcc, CatCard", "The ckcc protocol"), as
# coldcard-mk3-catcard-usb.wlt does on the Mk3, and further: the
# authenticated v3 link the Q's stock firmware speaks.
#
# The USB mode is a pre-login setting, kept in the settings volume, a
# LittleFS that CatCard mounts but never formats except in a factory
# reset (settings.rs `factory_wipe`). A Q only ever run by CatCard (this
# emulated board, the flash blank from the factory bootloader: a real Q
# leaves the factory under stock, which formats it) has none, and USB
# mode answers "not saved" ("prelogin: mount for writing failed"). So:
#
# 1. PIN 12-3456 (coldcard-q1-catcard-pin.inc), then Settings -> Debug ->
#    Factory Reset: "Factory reset? / PIN and ALL settings are ERASED",
#    "Really reset?", "Keep this firmware", the current PIN (prefix, the
#    words "carry vast", suffix); the store is overwritten and formatted,
#    and the device powers off ("Power Off"); power cycled, it is blank
#    again: "No PIN set";
# 2. PIN 12-3456 chosen again, and a new wallet made
#    (coldcard-q1-catcard-new.inc: the words read off the LCD, the quiz,
#    the fingerprint);
# 3. Settings (the grid's last cell: right, right, down) -> Hardware
#    On/Off (the ninth row) -> USB mode ("now CatCard") -> ckcc (Coldcard
#    tools), "computers will see it as a Coldcard", confirmed, "saved": the
#    device leaves the bus as 39f2:0401 and comes back as d13e:cc10;
# 4. wltemu's own ckcc host: `ncry` version 3 (`mypb`: the fingerprint and
#    master xpub are the words'), `mitm` (the session key signed by the
#    master key), `vers` and `blkc`, the BIP-84 account xpub;
# 5. the first BIP-84 address, shown on the LCD, equal to the words';
# 6. coldcard-q1-catcard-unsigned.psbt uploaded and signed (`stxn`, the
#    "Computer asks you to sign a Bitcoin transaction", then the review),
#    finalized by the device: the transaction verifies and pays the
#    60,000 sat (coldcard-q1-catcard-ckcc-unsigned.psbt is made from this
#    wallet's words; tests/coldcard_q1.rs keeps it so);
# 7. a message signed (`smsg`), verified for the address.
#
#   wltemu script scenarios/coldcard-q1-catcard-ckcc.wlt --out /tmp/catcard-q1-ckcc \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-q1
font       catcard-q1.glyphs
image      fw:7.0.0-beta1
bootloader fw:1.5.3Q:factory

include coldcard-q1-catcard-pin.inc

# 1. Factory reset, to have a settings volume.
press   right
run     1s
press   right
run     1s
press   enter
wait    screen ~ "About"                         within 10s
press   down
run     500ms
press   down
run     500ms
press   enter
wait    screen ~ "Warm Reset"                    within 10s
repeat  8
  press down
  run   300ms
end
run     1s
expect  screen ~ "Factory Reset"
press   enter
wait    screen ~ "PIN and ALL settings"          within 10s
press   enter
wait    screen ~ "Really reset?"                 within 10s
press   enter
wait    screen ~ "Keep this firmware"            within 10s
press   enter
wait    screen ~ "Current prefix"                within 10s
type    12
press   enter
wait    screen ~ "the ones you know"             within 20s
press   enter
wait    screen ~ "Current suffix"                within 10s
type    3456
press   enter
wait    screen ~ "Power Off"                     within 60s
png     q-ckcc-reset.png
power cycle
wait    screen ~ "No PIN set"                    within 120s

# 2. A PIN again, and a wallet.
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
include coldcard-q1-catcard-new.inc
checkpoint catcard-q1-ckcc-wallet

# 1. Settings -> Hardware On/Off -> USB mode -> ckcc.
press   right
run     1s
press   right
run     1s
press   down
run     1s
press   enter
wait    screen ~ "Idle timeout"                  within 10s
repeat  8
  press down
  run   300ms
end
run     1s
png     q-ckcc-settings.png
press   enter
wait    screen ~ "Keyboard EMU"                  within 10s
png     q-ckcc-hardware.png
press   enter
wait    screen ~ "now CatCard"                   within 10s
png     q-ckcc-usb-mode.png
press   down
run     1s
press   enter
wait    screen ~ "computers will see it"         within 10s
png     q-ckcc-ask.png
press   enter
wait    screen ~ "saved"                         within 20s
png     q-ckcc-saved.png
run     5s
diag
press   enter
run     1s
press   cancel
run     1s
press   cancel
run     1s
press   cancel
run     2s
png     q-ckcc-home.png

# 2. The v3 link, and who the device is.
ckcc    start v3
ckcc    expect mypb within 30s
capture XFP ckcc xfp
btc     fingerprint "$WORDS" "$XFP"
capture MASTER ckcc xpub
btc     xpub "$WORDS" m "$MASTER"
ckcc    mitm
ckcc    expect mitm within 60s
ckcc    send vers
ckcc    expect asci within 20s
capture VERS ckcc text
ckcc    send blkc
ckcc    expect asci text=BTC within 20s
ckcc    xpub m/84h/0h/0h
ckcc    expect xpub within 60s
capture XPUB ckcc xpub
btc     xpub "$WORDS" m/84h/0h/0h "$XPUB"

# 3. An address, shown on the device too.
ckcc    addr m/84h/0h/0h/0/0 p2wpkh
ckcc    expect addr within 60s
capture ADDR0 ckcc address
btc     address "$WORDS" m/84h/0h/0h/0/0 "$ADDR0"
wait    screen ~ "$ADDR0"                        within 30s
png     q-ckcc-address.png
press   enter
run     2s

# 4. A PSBT, reviewed and signed on the device, finalized.
ckcc    sign-psbt coldcard-q1-catcard-ckcc-unsigned.psbt finalize
wait    screen ~ "Bitcoin transaction"           within 120s
png     q-ckcc-asks.png
press   enter
wait    screen ~ "0.00060000 BTC"                within 120s
png     q-ckcc-review.png
repeat  20
  break if ckcc received tx
  press enter
  run   2s
end
ckcc    expect tx within 180s
capture TX ckcc tx
btc     tx "$TX" spends "$ADDR0" 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000
wait    screen ~ "Sent back"                     within 30s
png     q-ckcc-signed.png
press   enter
run     2s

# 5. A message: asked, shown, signed.
ckcc    msg m/84h/0h/0h/0/0 p2wpkh "signed in ckcc mode"
wait    screen ~ "message"                       within 60s
png     q-ckcc-message.png
repeat  10
  break if ckcc received msg
  press enter
  run   2s
end
ckcc    expect msg within 120s
capture MSGADDR ckcc address
btc     address "$WORDS" m/84h/0h/0h/0/0 "$MSGADDR"
capture SIG ckcc signature
btc     message "$MSGADDR" "$SIG" "signed in ckcc mode"
run     2s
png     q-ckcc-after.png
diag
