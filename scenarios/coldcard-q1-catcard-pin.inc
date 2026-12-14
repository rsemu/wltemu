# CatCard 7.0.0-beta1 on the Coldcard Q board (the 1.5.3Q factory
# bootloader): from reset to the menu of a blank device, PIN 12-3456
# chosen and logged in ("No PIN set" at 60 s, the anti-phishing words for
# 12 "carry vast", confirmed, "Setting PIN", the login), with checkpoints
# at "No PIN set" and at the menu (docs/automation.md, "Prefix states").
# Included by coldcard-q1-catcard-wallet.inc and
# coldcard-q1-catcard-ckcc.wlt.
#
# The including scenario names the model, image, bootloader and font.

run     60s
wait    screen ~ "No PIN set"                   within 30s
checkpoint catcard-q1-no-pin

press   enter
wait    screen ~ "New PIN prefix"               within 10s
type    12
press   enter
wait    screen ~ "the ones you know"            within 20s
press   enter
wait    screen ~ "New PIN suffix"               within 10s
type    3456
press   enter
wait    screen ~ "Repeat prefix"                within 20s
type    12
press   enter
run     2s
repeat 1
  break if screen ~ "Repeat suffix"
  press enter
end
wait    screen ~ "Repeat suffix"                within 20s
type    3456
press   enter
wait    screen ~ "PIN prefix"                   within 120s
run     1s
type    12
press   enter
wait    screen ~ "must be yours"                within 20s
type    3456
press   enter
wait    screen ~ "Scan QR"                      within 30s
run     1s
checkpoint catcard-q1-pin
