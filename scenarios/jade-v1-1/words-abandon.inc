# Jade v1.1: enter "abandon x11 about" by word number (1-based BIP-39
# indices: abandon 0001, about 0004) on the Recover Wallet number pad.
#
# Each digit is a spinner whose starting value Jade picks at random; the
# jog switch's forward step goes 0-9, then backspace and accept, round
# again. So each digit is stepped until the spinner reads it (box k at x =
# 50 + 35k), then taken with the front button; after the fourth Jade shows
# the word, which the front button accepts.
#
# Every step waits for Jade to redraw before the next: the digits are drawn
# with Jade's anti-snooping noise, a random letter under each glyph, and
# each random byte costs two AXP192 reads that sleep 20 ms each
# (`main/power/jadev11.inc`, `power_get_vusb`/`power_get_iusb`), so a redraw
# lags the press by a tenth of a second and more. Pressing on before it
# lands steps the spinner past the digit the screen still shows
# (docs/wallets/jade.md, *Input*).

# Word 1: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 2: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 3: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 4: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 5: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 6: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 7: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 8: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 9: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 10: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 11: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "1"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Before the last word Jade asks whether to enter it or pick it from the
# ones that make a valid checksum: "Existing" (selected) enters it.
wait    region 0 0 200 30 ~ "Final Word"   within 10s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 12: 0004
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 85 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 120 58 34 30 ~ "0"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 155 58 34 30 ~ "4"
mark
press   $NEXT
wait    screen changed               within 3s
settle  200ms                        within 3s
end
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
