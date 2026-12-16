# Jade Plus and Core before 1.0.42: enter "abandon x11 about" on the
# letter keyboard ("Insert word N"), as `scenarios/jade-v1-1/letters-abandon.inc`
# does on the v1.1 (whose notes apply), on the Plus's 320 x 170 screen.
#
# The keyboard is three rows of 28 x 30 keys, 32 pixels apart: A-J from
# x = 2, K-S from x = 18, T-Z, enter and backspace from x = 34, the rows
# from y = 70, 104 and 138. The selected key is filled green (#008A61):
# its top-left corner inside the border, clear of the letter, reads it.
# "Select word N" shows the candidate on a green bar, y 90 - 128.

# Word 1: abandon
wait    screen ~ "nsert word 1"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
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
wait    screen ~ "Final Word"         within 10s
settle  300ms                        within 5s
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s

# Word 12: about
wait    screen ~ "nsert word 12"   within 10s
settle  300ms                        within 5s
repeat  40
break if region 5 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 5 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
repeat  40
break if region 37 73 6 6 colour 008A61 50
press   right
settle  200ms                        within 3s
end
expect  region 37 73 6 6 colour 008A61 50
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
wait    screen ~ "Select word 12"   within 10s
settle  300ms                        within 5s
repeat  12
break if region 40 90 240 38 ~ "about"
press   right
settle  200ms                        within 3s
end
expect  region 40 90 240 38 ~ "about"
mark
press   front
wait    screen changed               within 3s
settle  300ms                        within 5s
