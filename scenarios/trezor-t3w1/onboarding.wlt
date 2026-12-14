# Trezor Safe 7: onboarding, a new wallet, natively over THP.
#
# wltemu is the host and speaks THP (pair.inc: the channel, the handshake,
# pairing by the code on the screen). On the seedless session:
# `ResetDevice` (12 words, BIP-39); the device's own screens driven by
# touch: the terms ("Hold to continue"), the host's entropy, "Wallet
# created.", the backup intro (three pages of Continue), the 12 words one
# to a page (read off the screen, the down arrow to the next), "I wrote
# down all 12 words in order" held, then the backup check: "Select word N
# from your wallet backup" among three answers, the right one tapped.
# Checked by wltemu's own BIP-39/32: the words read are a valid mnemonic
# and derive the address the device then reports on a session with the
# seed (ThpCreateNewSession).

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

include home.inc
include pair.inc
trezor  autoack off              # tap only once the terms are up
trezor  send   ResetDevice strength=128 label=wltemu backup_type=Bip39
trezor  expect ButtonRequest within 30s
trezor  send   ButtonAck
trezor  autoack on
wait    screen ~ "continuing" within 30s
settle  500ms               within 20s
png     terms.png
touch   190 475 2500ms                   # Hold to continue
trezor  expect EntropyRequest within 60s
trezor  send   EntropyAck entropy=hex:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
wait    screen ~ "created" within 60s
settle  500ms               within 20s
png     wallet-created.png
# "Wallet created.", "Back up your new wallet now.", "Your wallet backup
# contains 12 words", "Never put your backup anywhere digital.", "Write the
# following 12 words in order": Continue on each, until the first word.
repeat  8
  touch   190 475 100ms                  # Continue
  settle  500ms             within 30s
  break if region 0 380 120 30 ~ "/12"
end
env     WORDS ""
repeat  12
  wait    screen ~ "Wallet backup" within 30s
  settle  300ms             within 30s
  append  WORDS region 0 190 380 90 nospace
  png     word-$N.png
  touch   273 475 100ms                  # the down arrow (Continue on the last)
  settle  300ms             within 30s
end
btc     mnemonic "$WORDS" count 12
wait    screen ~ "wrote down" within 30s
settle  500ms               within 30s
png     wrote-down.png
touch   190 475 3000ms                   # Hold to confirm
wait    screen ~ "quick" within 30s
settle  500ms               within 30s
png     check-intro.png
touch   190 475 100ms                    # Continue
# Three questions for a 12-word backup: "Select word N from your wallet
# backup", three answers one under the other.
repeat  3
  wait    region 0 95 380 32 ~ "from your" within 30s
  settle  300ms             within 30s
  capture Q region 0 95 380 32
  nth     W "$WORDS" $Q
  png     check-$N.png
  tap-match $W region 0 195 380 70 region 0 305 380 70 region 0 415 380 70
  settle  500ms             within 30s
end
# Whatever the device says after the check, Continue until it says Success.
repeat  6
  settle  500ms             within 30s
  break if trezor received Success
  png     after-check-$N.png
  touch   190 475 100ms                  # Continue
end
trezor  expect Success within 60s
trezor  send   ThpCreateNewSession
trezor  expect Success within 60s
trezor  send   GetFeatures
trezor  expect Features initialized=true label=wltemu within 30s
trezor  send   GetAddress address_n=m/84h/0h/0h/0/0 script_type=SPENDWITNESS
trezor  expect Address within 60s
capture ADDR trezor address
btc     address "$WORDS" m/84h/0h/0h/0/0 $ADDR
png     onboarded.png
