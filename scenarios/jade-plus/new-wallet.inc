# Jade Plus and Core: the steps of `new-wallet.wlt` (as the v1.1's, whose
# notes apply) on the 320 x 170 screen: the word pages below a 34-pixel
# title bar; the quiz's three rows 30/40/30 of the body, the carousel's
# word in the middle half of whichever row it is (Jade's
# `make_confirm_mnemonic_word_activity`). `$BOARD` is the board type the
# RPC reports.

include ../jade-plus/first-screen.inc

press   front
wait    screen ~ "For setup instructions"      within 5s
settle  500ms                                  within 5s
press   front
wait    screen ~ "Setup Type"                  within 5s
settle  500ms                                  within 5s
press   front
wait    screen ~ "Setup Method"                within 5s
settle  500ms                                  within 5s
press   front
wait    screen ~ "These words are your"        within 10s
settle  500ms                                  within 5s

# The recovery phrase, four words a page.
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
wait    screen ~ "Recovery Phrase"             within 5s
capture WORDS region 0 35 320 135 words
png     jade-plus-words-1.png
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
append  WORDS region 0 35 320 135 words
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
append  WORDS region 0 35 320 135 words
btc     mnemonic $WORDS count 12

# The quiz: each "Confirm word N" answered by stepping the carousel to
# word N. The words around it are the phrase's own (N-1 and N+1, or the
# two before the last), so the one of the three rows that reads word N is
# the carousel.
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
repeat  8
break if not screen ~ "Confirm word"
capture T region 0 0 320 34 nospace
nth     WANT "$WORDS" "$T"
repeat  40
settle  300ms                                  within 5s
break if region 80 38 160 46 ~ "$WANT"
break if region 80 79 160 46 ~ "$WANT"
break if region 80 120 160 46 ~ "$WANT"
press   right
end
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
end

# Select Connection: USB (selected), then QR. The Core, with no camera,
# goes straight to USB.
repeat  50
break if screen ~ "Select Connection"
break if screen ~ "compatible wallet"
run     200ms
end
repeat  1
break if not screen ~ "Select Connection"
settle  500ms                                  within 5s
press   front
end
wait    screen ~ "to a compatible wallet"      within 10s
png     jade-plus-connect.png

jade    send get_version_info
jade    expect ok BOARD_TYPE=$BOARD JADE_STATE=UNSAVED JADE_HAS_PIN=false
