# Jade v1.1: enter "abandon x11 about" by word number (1-based BIP-39
# indices: abandon 0001, about 0004) on the Recover Wallet number pad.
#
# Each digit is a spinner whose starting value Jade picks at random; the
# jog switch's forward step goes 0-9, then backspace and accept, round
# again. So each digit is stepped until the spinner reads it (box k at x =
# 50 + 35k), then taken with the front button; after the fourth Jade shows
# the word, which the front button accepts.

# Word 1: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 2: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 3: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 4: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 5: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 6: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 7: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 8: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 9: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 10: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Word 11: 0001
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "1"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms

# Before the last word Jade asks whether to enter it or pick it from the
# ones that make a valid checksum: "Existing" (selected) enters it.
wait    region 0 0 200 30 ~ "Final Word"   within 10s
press   front
run     300ms

# Word 12: 0004
settle  300ms   within 5s
wait    region 0 0 240 30 ~ "/12"   within 5s
repeat  12
break if region 50 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 85 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 120 58 34 30 ~ "0"
press   right
run     200ms
end
press   front
run     300ms
repeat  12
break if region 155 58 34 30 ~ "4"
press   right
run     200ms
end
press   front
run     300ms
settle  300ms   within 5s
press   front
run     300ms
