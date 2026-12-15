# Jade v1.1: set up a new wallet. Set Up Jade -> Begin Setup -> Create
# New Wallet; the twelve words Jade generates are read off its three
# pages, checked to be a valid BIP-39 mnemonic, and given back in Jade's
# confirmation quiz ("Confirm word N": the word picked on a carousel).
# Then USB as the connection, and Jade waits for its companion app, which
# would set the PIN with Blockstream's PIN server; over the CBOR RPC its
# state is then "unsaved" (keys in memory, no PIN yet).
#
# A select press on these screens is sometimes not taken (the word pages,
# the continue screens): each is pressed again, up to three times, until
# the screen changes, two seconds apart (docs/wallets/jade.md, *Open
# questions*).
#
#   wltemu script scenarios/jade-v1-1/new-wallet.wlt

include first-screen.inc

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
repeat  3
press   front
repeat  10
run     200ms
break if screen changed
end
break if screen changed
end
settle  500ms                                  within 10s
wait    screen ~ "Recovery Phrase"             within 5s
capture WORDS region 0 28 240 107 words
png     jade-words-1.png
mark
repeat  3
press   front
repeat  10
run     200ms
break if screen changed
end
break if screen changed
end
settle  500ms                                  within 10s
append  WORDS region 0 28 240 107 words
mark
repeat  3
press   front
repeat  10
run     200ms
break if screen changed
end
break if screen changed
end
settle  500ms                                  within 10s
append  WORDS region 0 28 240 107 words
btc     mnemonic $WORDS count 12

# The quiz: each "Confirm word N" answered by stepping the carousel to
# word N. The words around it are the phrase's own (N-1 and N+1, or the
# two before the last), so the one of the three rows that reads word N is
# the carousel.
mark
repeat  3
press   front
repeat  10
run     200ms
break if screen changed
end
break if screen changed
end
settle  500ms                                  within 10s
repeat  8
break if not screen ~ "Confirm word"
capture T region 0 0 240 30 nospace
nth     WANT "$WORDS" "$T"
repeat  40
settle  300ms                                  within 5s
break if region 50 28 140 36 ~ "$WANT"
break if region 50 62 140 36 ~ "$WANT"
break if region 50 95 140 36 ~ "$WANT"
press   right
end
mark
repeat  3
press   front
repeat  10
run     200ms
break if screen changed
end
break if screen changed
end
settle  500ms                                  within 10s
end

# Select Connection: USB (selected), then QR.
wait    screen ~ "Select Connection"           within 10s
settle  500ms                                  within 5s
press   front
wait    screen ~ "to a compatible wallet"      within 10s
png     jade-connect.png

jade    send get_version_info
jade    expect ok BOARD_TYPE=JADE_V1.1 JADE_STATE=UNSAVED JADE_HAS_PIN=false
