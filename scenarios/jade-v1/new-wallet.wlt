# Jade v1.0: set up a new wallet, as `scenarios/jade-v1-1/new-wallet.wlt`
# does on the v1.1 (whose notes apply): the same 240 x 135 screen and
# screens, the wheel turned a detent for each step (`wheel-left`, `wheel-
# right`) where the v1.1 steps its jog switch, the front button to select.
#
#   wltemu script scenarios/jade-v1/new-wallet.wlt

model   jade-v1
image   fw:1.0.42
font    jade-v1-1.glyphs
env     PREV wheel-left
env     NEXT wheel-right

include ../jade-v1-1/first-screen.inc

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
capture WORDS region 0 28 240 107 words
png     jade-v1-words-1.png
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
append  WORDS region 0 28 240 107 words
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
append  WORDS region 0 28 240 107 words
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
capture T region 0 0 240 26 nospace
nth     WANT "$WORDS" "$T"
repeat  40
settle  300ms                                  within 5s
break if region 50 28 140 36 ~ "$WANT"
break if region 50 62 140 36 ~ "$WANT"
break if region 50 95 140 36 ~ "$WANT"
press   wheel-right
end
mark
press   front
wait    screen changed                         within 5s
settle  500ms                                  within 10s
end

# Select Connection: USB (selected), then QR.
wait    screen ~ "Select Connection"           within 10s
settle  500ms                                  within 5s
press   front
wait    screen ~ "to a compatible wallet"      within 10s
png     jade-v1-connect.png

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE JADE_STATE=UNSAVED JADE_HAS_PIN=false
