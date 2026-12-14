# Restore "abandon x11 about" (12 words, BIP-39) over THP, as a host does
# it: pair (pair.inc), then RecoveryDevice on the seedless session, the
# device's own screens driven by touch: the terms ("Hold to continue"),
# "Select the number of words" (12), "Enter each word of your wallet
# backup in order." (Continue), then each word on the multi-tap keyboard
# ("Word N of 12", N read off the screen): its first four letters typed,
# the check mark (the word completes, in green), the word at the top
# tapped to take it.
# "Wallet recovery completed." (Continue), Success. A session with the
# seed (ThpCreateNewSession) for what follows.

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

env     MNEMONIC "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"
include home.inc
include pair.inc
trezor  autoack off              # tap only once the terms are up
trezor  send   RecoveryDevice word_count=12 label=wltemu enforce_wordlist=true
trezor  expect ButtonRequest within 30s
trezor  send   ButtonAck
trezor  autoack on
wait    screen ~ "continuing" within 30s
settle  500ms               within 20s
touch   190 475 2500ms                   # Hold to continue
wait    screen ~ "number of" within 30s
settle  500ms               within 20s
touch   110 235 100ms                    # 12
wait    screen ~ "each word" within 30s
settle  500ms               within 20s
touch   190 475 100ms                    # Continue
repeat  12
  wait    region 260 25 120 50 ~ "of 12" within 10s
  settle  300ms within 10s
  capture Q region 260 25 120 25        # "Word N", read off the screen
  nth     W "$MNEMONIC" $Q
  prefix  W4 $W 4
  multitap $W4 abc=67,148 def=190,148 ghi=312,148 jkl=67,250 mno=190,250 pqr=312,250 stu=67,352 vwx=190,352 yz=312,352
  run     300ms
  touch   312 453 100ms                  # the check mark: the word completes
  settle  300ms within 30s
  touch   190 52 100ms                   # the word, now green: take it
  settle  300ms within 30s
end
wait    screen ~ "completed" within 60s
settle  500ms               within 20s
png     words-entered.png
touch   190 475 100ms                    # Continue
trezor  expect Success within 60s
trezor  send   ThpCreateNewSession
trezor  expect Success within 60s
trezor  send   GetFeatures
trezor  expect Features initialized=true label=wltemu within 30s
checkpoint restored
