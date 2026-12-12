# CatCard on the Mk3 board: "Allow during session" in its host-wallet
# flow (CatCard docs/USB.md, "One address, by its path" and "What 'Allow
# during session' covers, exactly"), driven by wltemu's `catcard` steps
# (src/drive/catcard.rs), every answer checked against the wallet's words
# by wltemu's own Bitcoin code (`btc` steps).
#
# The wallet is coldcard-mk3-catcard-usb.wlt's (coldcard-mk3-catcard-
# wallet.inc and its checkpoint). Then:
#
# 1. pair (the code read off the OLED and compared with the host's);
#    HostInfo's session byte is 00: nothing allowed, nothing shared;
# 2. HostAddressAt m/84'/0'/0'/0/5: "Share address", the cursor moved up
#    to "Allow during session" and the box ticked, then "Share it": the
#    address is the words'; HostInfo's session byte is now 03 (allowed,
#    something shared);
# 3. HostAddressAt m/84'/0'/0'/0/7, m/49'/0'/0'/0/2 and m/86'/0'/0'/0/1:
#    answered without a question (nothing to press), each the words';
# 4. the allowance does not cover a signature: HostSignMessage by
#    m/84'/0'/0'/0/7, a key the session was given, is put to the person
#    and accepted; the signature verifies for that key's address;
# 5. nor `show`: HostAddressAt m/84'/0'/0'/0/7 with `show` asks "Same as
#    the computer shows?" and answers only when the person says yes;
# 6. a new pairing ends the session and with it the allowance: HostInfo
#    says 00 again and HostAddressAt m/84'/0'/0'/0/7 is a question again,
#    declined on the device (the host hears Declined).
#
#   wltemu script scenarios/coldcard-mk3-catcard-allow.wlt --out /tmp/catcard-allow \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-mk3
font       catcard-mk3.glyphs
image      fw:7.0.0-beta1
bootloader fw:3.0.6

include coldcard-mk3-catcard-wallet.inc

# "Wallet created": OK, the home menu.
press   ok
run     3s

# 1. Pairing, as in coldcard-mk3-catcard-pair.wlt.
catcard pair within 5s
capture CODE catcard code
wait    region 0 14 122 18 ~ "$CODE"                within 5s
press   ok
run     1s
catcard confirm within 5s
catcard send   HostInfo
catcard expect Ok 010300 within 5s

# 2. One address, the allowance ticked on the way.
catcard address btc p2wpkh m/84h/0h/0h/0/5
repeat  8
  break if region 0 0 122 64 ~ "Share it"
  press ok
  run   2s
end
png     allow-share.png
press   5
run     1s
press   ok
run     1s
png     allow-ticked.png
press   8
run     1s
press   ok
catcard result within 60s
capture ADDR5 catcard address
btc     address "$WORDS" m/84h/0h/0h/0/5 "$ADDR5"
run     2s
png     allow-after.png
expect  region 0 0 122 64 !~ "Share address"
catcard send   HostInfo
catcard expect Ok 010303 within 5s

# 3. Later addresses by path, of any type: no question, nothing pressed.
catcard address btc p2wpkh m/84h/0h/0h/0/7
catcard result within 30s
capture ADDR7 catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$ADDR7"
catcard address btc p2sh-p2wpkh m/49h/0h/0h/0/2
catcard result within 30s
capture ADDR49 catcard address
btc     address "$WORDS" m/49h/0h/0h/0/2 "$ADDR49"
catcard address btc p2tr m/86h/0h/0h/0/1
catcard result within 30s
capture ADDR86 catcard address
btc     address "$WORDS" m/86h/0h/0h/0/1 "$ADDR86"
run     2s
png     allow-unasked.png
expect  region 0 0 122 64 ~ "Utils"

# 4. A signature is still asked for: a message by m/84'/0'/0'/0/7, a key
# the session was given (USB.md: "A key shared this way may sign").
catcard message btc p2wpkh bip137 m/84h/0h/0h/0/7 "allowed, still asked"
wait    region 0 0 122 64 ~ "Bitcoin message"     within 10s
png     allow-message.png
press   ok
wait    region 0 0 122 64 ~ "allowed, still asked" within 20s
repeat  8
  break if region 0 0 122 64 ~ "Sent back"
  press ok
  run   2s
end
catcard result within 60s
capture MSGADDR catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$MSGADDR"
capture SIG catcard signature
btc     message "$MSGADDR" "$SIG" "allowed, still asked"
press   ok
run     2s

# 5. `show` is still put to the person: the address on the screen, the
# result only once it is confirmed.
catcard address btc p2wpkh m/84h/0h/0h/0/7 show
wait    region 0 0 122 59 ~ "$ADDR7"              within 20s
png     allow-show.png
catcard send   HostResult 00000000
catcard expect NotNow within 5s
repeat  8
  break if region 0 0 122 64 ~ "Sent back"
  press ok
  run   2s
end
catcard result within 60s
capture SHOWN catcard address
btc     address "$WORDS" m/84h/0h/0h/0/7 "$SHOWN"
press   ok
run     2s

# 6. A new pairing is a new session: the allowance is gone with it.
run     6s
catcard pair within 5s
capture CODE2 catcard code
wait    region 0 14 122 18 ~ "$CODE2"               within 5s
press   ok
run     1s
catcard confirm within 5s
catcard send   HostInfo
catcard expect Ok 010300 within 5s
catcard address btc p2wpkh m/84h/0h/0h/0/7
wait    region 0 0 122 64 ~ "address at"          within 10s
png     allow-asked-again.png
press   x
catcard result Declined within 30s
wait    region 0 0 122 64 ~ "Declined"            within 10s
press   ok
run     2s
