# Jade v1.1 before 1.0.42: enter "abandon x11 about" on the letter
# keyboard ("Insert word N"), as releases before recovery by word number
# take a recovery phrase (1.0.41's `get_wordlist_words`,
# `main/process/mnemonic.c`; `make_enter_wordlist_word_activity`,
# `main/ui/mnemonic.c`).
#
# The keyboard is three rows of 24-pixel keys: A-J from x = 0, K-S from
# x = 8, T-Z, enter and backspace from x = 16, the rows' keys at y = 56,
# 83 and 110. Only letters that continue a BIP-39 word are live, and Jade
# selects one of them at random; the jog switch steps through the live
# keys in order, and the selected key is drawn filled in green (its middle
# averages about #1D9773, an unselected key's about #242424). So each
# letter is stepped to until its key reads green, then taken with the
# front button. After "ab" ten words are left, few enough that Jade offers
# them on a carousel ("Select word N", the word read off its green bar),
# "abandon" first: the front button
# takes it, or three steps forward reach "about".

# Word 1: abandon
wait    screen ~ "nsert word 1"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 1"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 2: abandon
wait    screen ~ "nsert word 2"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 2"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 3: abandon
wait    screen ~ "nsert word 3"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 3"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 4: abandon
wait    screen ~ "nsert word 4"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 4"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 5: abandon
wait    screen ~ "nsert word 5"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 5"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 6: abandon
wait    screen ~ "nsert word 6"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 6"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 7: abandon
wait    screen ~ "nsert word 7"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 7"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 8: abandon
wait    screen ~ "nsert word 8"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 8"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 9: abandon
wait    screen ~ "nsert word 9"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 9"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 10: abandon
wait    screen ~ "nsert word 10"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 10"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 11: abandon
wait    screen ~ "nsert word 11"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 11"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Before the last word Jade asks whether to enter it or pick it from the
# ones that make a valid checksum: "Existing" (selected) enters it.
wait    region 0 0 200 30 ~ "Final Word"   within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 12: about
wait    screen ~ "nsert word 12"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 5 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 29 59 14 16 colour 1D9773 50
press   right
settle  200ms                        within 3s
end
expect  region 29 59 14 16 colour 1D9773 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 12"   within 10s
settle  300ms                        within 5s
repeat  12
break if region 20 72 200 28 ~ "about"
press   right
settle  200ms                        within 3s
end
expect  region 20 72 200 28 ~ "about"
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
