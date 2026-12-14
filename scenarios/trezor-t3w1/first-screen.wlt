# Trezor Safe 7: from power-on to the home screen and the device menu.
#
# The stock image on the bootloader it carries (`bootloader auto`: 2.13.1
# carries 2.1.17), the unit's pairing secrets provisioned on its BLE part
# and TROPIC01 as a factory leaves them (docs/wallets/trezor.md, *Safe 7*).
# The firmware passes the BLE authentication, opens its TROPIC01 session,
# shows "Trezor Safe 7", then its home screen, with the label "Trezor
# Safe 7" in the top bar; a tap on the menu button opens the device menu
# (touch on PC3), and its close button goes back home. Then the host: the
# device enumerates on USB (OTG_HS, rsemu#270) and answers a plain
# `Initialize` with `Failure` `InvalidProtocol`: every Safe 7 release
# speaks only the Trezor Host Protocol (THP; the old framing is refused
# whatever is sent; pair.wlt and the wire-protocol scenarios speak THP:
# docs/wallets/trezor.md, *Safe 7: THP*).

model      trezor-t3w1
image      fw:2.13.1
bootloader auto                 # the 2.1.17 the image carries
font       trezor-t3w1.glyphs
seed       1

wait    screen ~ "Safe"     within 10s    # the welcome: "Trezor / Safe / 7"
expect  screen ~ "Trezor"
png     welcome.png
# The home screen: its label in the top bar beside the battery (2.11.1
# on), or large under it (2.9.3 - 2.11.0). The label alternates with the
# battery's percentage, so look every 250 ms for 15 s. All of it, words and
# spaces: every release breaks out of this loop on the label (matrix,
# 2026-12-14).
repeat 60
break if region 60 30 320 40 ~ "Trezor Safe 7"
break if region 20 38 320 45 ~ "Trezor Safe 7"
run     250ms
end
settle  1s                  within 10s
png     home.png
diag
touch   190 475 100ms                     # the menu button (a tap as long as a finger's)
wait    screen ~ "Settings" within 5s
expect  screen ~ "Pair &"                 # "Pair & Connect" ("Pair & connect" on 2.9.3)
expect  screen ~ "Power"
settle  1s                  within 10s
png     menu.png
touch   340 48 100ms                      # close
wait    screen !~ "Settings" within 5s
settle  1s                  within 10s
expect  screen !~ "Power"
trezor  start
trezor  send   Initialize
trezor  expect Failure code=InvalidProtocol within 10s
