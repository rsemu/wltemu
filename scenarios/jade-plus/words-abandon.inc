# Jade Plus and Core: enter "abandon x11 about" by word number on the
# Recover Wallet number pad, as `scenarios/jade-v1-1/words-abandon.inc`
# does on the v1.1 (whose notes apply), on the Plus's 320 x 170 screen:
# the four digit boxes 35 pixels apart from x = 90, the digit at y 74 - 114.

# Word 1: 0001
settle  300ms   within 5s
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "1"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "1"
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
wait    region 0 0 320 34 ~ "Final Word"   within 10s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s

# Word 12: 0004
settle  300ms   within 5s
wait    region 0 0 320 34 ~ "/12"   within 5s
repeat  12
break if region 90 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 90 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 125 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 125 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 160 74 34 40 ~ "0"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 160 74 34 40 ~ "0"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
repeat  12
break if region 195 74 34 40 ~ "4"
mark
press   right
wait    screen changed               within 3s
settle  200ms                        within 3s
end
expect  region 195 74 34 40 ~ "4"
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
mark
press   front
wait    screen changed               within 3s
settle  200ms                        within 3s
