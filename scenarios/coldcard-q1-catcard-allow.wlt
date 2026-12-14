# CatCard on the Coldcard Q board: "Allow during session" in its
# host-wallet flow (CatCard docs/USB.md, "One address, by its path" and
# "What 'Allow during session' covers, exactly"), as
# coldcard-mk3-catcard-allow.wlt does on the Mk3, driven by wltemu's
# `catcard` steps, every answer checked against the wallet's words by
# wltemu's own Bitcoin code (`btc` steps).
#
# The wallet is coldcard-q1-catcard.wlt's (coldcard-q1-catcard-wallet.inc
# and its checkpoint). Then:
#
# 1. pair (the code read off the LCD and compared with the host's);
#    HostInfo's session byte is 00: nothing allowed, nothing shared;
# 2. HostAddressAt m/84'/0'/0'/0/5: "Computer asks for the Bitcoin
#    address at", read to its end, then "Share address" with the cursor
#    on "Share it": up to "Allow during session", ENTER ticks it, down,
#    ENTER: the address is the words'; the session byte is now 03
#    (allowed, something shared);
# 3. HostAddressAt m/84'/0'/0'/0/7, m/49'/0'/0'/0/2 and m/86'/0'/0'/0/1:
#    answered without a question (nothing pressed), each the words';
# 4. the allowance does not cover a signature: HostSignMessage by
#    m/84'/0'/0'/0/7, a key the session was given, is put to the person
#    and accepted; the signature verifies for that key's address;
# 5. nor `show`: HostAddressAt m/84'/0'/0'/0/7 with `show` puts the address
#    on the LCD and answers only when the person says yes;
# 6. a new pairing ends the session and with it the allowance: HostInfo
#    says 00 again and HostAddressAt m/84'/0'/0'/0/7 is a question again,
#    declined on the device (the host hears Declined).
#
#   wltemu script scenarios/coldcard-q1-catcard-allow.wlt --out /tmp/catcard-q1-allow \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-q1
font       catcard-q1.glyphs
image      fw:7.0.0-beta1
bootloader fw:1.5.3Q:factory

include coldcard-q1-catcard-wallet.inc

# 1. Pairing, as in coldcard-q1-catcard.wlt.
catcard pair within 5s
capture CODE catcard code
wait    screen ~ "$CODE"                         within 10s
press   enter
run     1s
catcard confirm within 10s
catcard send   HostInfo
catcard expect Ok 010700 within 5s

# 2. One address, the allowance ticked on the way.
catcard address btc p2wpkh m/84h/0h/0h/0/5
wait    screen ~ "address at"                    within 20s
png     q-allow-asked.png
repeat  8
  break if screen ~ "Share it"
  press enter
  run   2s
end
png     q-allow-share.png
press   up
run     1s
press   enter
run     1s
png     q-allow-ticked.png
press   down
run     1s
press   enter
catcard result within 120s
capture ADDR5 catcard address
btc     address "$WORDS" m/84h/0h/0h/0/5 "$ADDR5"
run     2s
png     q-allow-after.png
expect  screen !~ "Share address"
catcard send   HostInfo
catcard expect Ok 010703 within 5s

# 3. Later addresses by path, of any type: no question, nothing pressed.
catcard address btc p2wpkh m/84h/0h/0h/0/7
catcard result within 120s
capture ADDR7 catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$ADDR7"
catcard address btc p2sh-p2wpkh m/49h/0h/0h/0/2
catcard result within 120s
capture ADDR49 catcard address
btc     address "$WORDS" m/49h/0h/0h/0/2 "$ADDR49"
catcard address btc p2tr m/86h/0h/0h/0/1
catcard result within 120s
capture ADDR86 catcard address
btc     address "$WORDS" m/86h/0h/0h/0/1 "$ADDR86"
run     2s
png     q-allow-unasked.png
expect  screen !~ "address at"

# 4. A signature is still asked for: a message by m/84'/0'/0'/0/7, a key
# the session was given (USB.md: "A key shared this way may sign").
catcard message btc p2wpkh bip137 m/84h/0h/0h/0/7 "allowed, still asked"
wait    screen ~ "Bitcoin message"               within 20s
png     q-allow-message.png
press   enter
wait    screen ~ "allowed, still asked"          within 30s
repeat  8
  break if screen ~ "Sent back"
  press enter
  run   2s
end
catcard result within 120s
capture MSGADDR catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$MSGADDR"
capture SIG catcard signature
btc     message "$MSGADDR" "$SIG" "allowed, still asked"
press   enter
run     2s

# 5. `show` is still put to the person: the address on the screen, the
# result only once it is confirmed.
catcard address btc p2wpkh m/84h/0h/0h/0/7 show
wait    screen ~ "Same as the computer shows?"   within 60s
png     q-allow-show.png
catcard send   HostResult 00000000
catcard expect NotNow within 5s
repeat  8
  break if screen ~ "Sent back"
  press enter
  run   2s
end
catcard result within 120s
capture SHOWN catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$SHOWN"
press   enter
run     2s

# 6. A new pairing is a new session: the allowance is gone with it.
run     6s
catcard pair within 5s
capture CODE2 catcard code
wait    screen ~ "$CODE2"                        within 10s
press   enter
run     1s
catcard confirm within 10s
catcard send   HostInfo
catcard expect Ok 010700 within 5s
catcard address btc p2wpkh m/84h/0h/0h/0/7
wait    screen ~ "address at"                    within 20s
png     q-allow-asked-again.png
press   cancel
catcard result Declined within 60s
wait    screen ~ "Declined"                      within 20s
png     q-allow-declined.png
press   enter
run     2s
