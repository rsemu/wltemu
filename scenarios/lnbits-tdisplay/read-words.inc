# The 24 words of the wallet on the screen, one per page: `/seed 1` shows
# word 1 ("Word 1:" over the word, in green), and each press of accept the
# next (`wallet/719_show_seed.ino`). The words never leave the device over
# the link; they are read off the screen into $WORDS.

lnbits  send /seed 1
lnbits  expect /seed 1 displayed                within 10s
wait    region 0 0 240 30 ~ "Word 1"            within 5s
settle  300ms                                   within 5s
png     lnbits-word-1.png
capture WORDS region 0 50 240 30 nospace
repeat  23
  mark    screen
  press   accept
  wait    screen changed                        within 5s
  settle  300ms                                 within 5s
  append  WORDS region 0 50 240 30 nospace
end
