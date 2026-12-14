# Power-on to the home screen: the welcome ("Trezor / Safe / 7"), then the
# home screen with its label read (first-screen.wlt explains the two
# places it is drawn and why the loop looks every 250 ms).
wait    screen ~ "Safe"     within 10s
repeat 60
break if region 60 30 320 40 ~ "Trezor Safe 7"
break if region 20 38 320 45 ~ "Trezor Safe 7"
run     250ms
end
settle  1s                  within 10s
