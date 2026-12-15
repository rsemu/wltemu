# Krux on the Maix Cube, signing: what the Krux signing scenarios share
# (`include sign-review.inc` after the PSBT has gone in through the camera).
# The summary of scenarios/coldcard-mk3/unsigned.psbt is on the screen: its
# amounts, the spend, the change, then Sign to QR code. The signed PSBT is
# on the screen when this ends, in the format it came in.

wait    screen ~ "Fee:"                   within 10s
settle  700ms                             within 10s
png     krux-cube-psbt-summary.png
expect  screen ~ "Inputs (1):"
expect  screen ~ "0.00 100 000"
expect  screen ~ "0.00 060 000"
# The change's two lines touch on the Cube (the "g" of "Change" and the
# "(" under it): each is read in its own rows.
expect  region 0 113 240 13 ~ "Self-transfer or Change"
expect  region 0 128 240 13 ~ "0.00 039 000"
expect  screen ~ "Fee: ₿ 0.00 001 000 (1.1%)"

# The spend, then the change, then the menu: Sign to QR code.
press   a
wait    screen ~ "1. Spend:"              within 10s
settle  700ms                             within 10s
expect  screen ~ "w508 d6qe"
press   a
wait    screen ~ "1. Change: 1/0"         within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "Sign to QR code"        within 10s
settle  700ms                             within 10s
press   b
settle  500ms                             within 10s
# Sign to QR code: the signed PSBT cycles as animated codes, so the
# screen never settles.
press   a
