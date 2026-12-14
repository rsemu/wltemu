# Trezor Safe 7: suspend and wake on the power button.
#
# From the home screen a press of the power button suspends the device:
# the screen goes dark (the backlight enable, PB9, low). A second press
# wakes it. The firmware restarts the BLE part, pulses the OPTIGA's reset
# (PD10 [?]) and restarts the MCU into the bootloader. The bootloader opens
# the OPTIGA again and hands back to the firmware, which draws its home
# screen. This is the path that showed rsemu#267's "IA @ 0x0C0337B8"
# screen, and then "Cannot initialize optiga" before PD10 was wired
# (docs/wallets/trezor.md, *Safe 7: round 10*).

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

wait    screen ~ "Safe"     within 10s
repeat 60
break if region 60 30 320 40 ~ "Trezor Safe 7"
break if region 20 38 320 45 ~ "Trezor Safe 7"
run     250ms
end
repeat 1                                # the label, in one place or the other
break if region 60 30 320 40 ~ "Trezor Safe 7"
expect  region 20 38 320 45 ~ "Trezor Safe 7"
end
settle  1s                  within 10s
png     home.png
press   power                           # suspend
wait    screen blank         within 5s
png     suspended.png
run     2s
expect  screen blank
press   power                           # wake
wait    screen lit          within 10s
# Home again, through the bootloader: the label comes back in the top bar.
repeat 60
break if region 60 30 320 40 ~ "Trezor Safe 7"
break if region 20 38 320 45 ~ "Trezor Safe 7"
run     250ms
end
repeat 1                                # the label, in one place or the other
break if region 60 30 320 40 ~ "Trezor Safe 7"
expect  region 20 38 320 45 ~ "Trezor Safe 7"
end
expect  screen !~ "rsod"                 # an error screen's "Please visit trezor.io/rsod"
expect  screen !~ "Failure"
settle  1s                  within 10s
png     woken.png
diag
