# CatCard 7.0.0-beta1 on the Coldcard Q board: a new wallet made at the
# menu of a device with a PIN and no seed. New -> 12 words -> "Create
# wallet?" -> the entropy screens -> "Add your own?" (device only) ->
# "Entropy OK" -> the words, read off the LCD left of the noise art
# (x < 250) and checked as BIP-39 -> the quiz, answered with `nth` ->
# "Wallet created" -> the menu, whose status bar names the wallet: its
# fingerprint is the words'. Sets WORDS. Included by
# coldcard-q1-catcard-wallet.inc and coldcard-q1-catcard-ckcc.wlt.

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
