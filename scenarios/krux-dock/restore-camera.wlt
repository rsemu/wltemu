# Krux on the Maix Dock: load the BIP-39 test mnemonic through the camera,
# as a QR code of its words, and check the fingerprint and the first
# native-segwit receive address it shows against the words.
#
# The real boot chain (boot ROM, Kboot, MaixPy) from a freshly flashed NOR
# to the loaded wallet is `load-abandon.inc`. The font is learned from this
# board's screens (`krux-240x320.glyphs`, kept out of the repository:
# docs/automation.md, "Reading text"); docs/wallets/krux.md has how.
#
# The words are BIP-39's test mnemonic "abandon x11 about" (BIP-39 test
# vectors, all-zero entropy): master fingerprint 73c5da0a, first BIP-84
# address bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu. Both are read off the
# screen and checked by `btc` steps, not compared with constants.
#
#   wltemu script scenarios/krux-dock/restore-camera.wlt
#
# About 16 s of virtual time (21 s on the Cube, whose buttons each wait
# for a still screen).

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include load-abandon.inc
png     krux-dock-loaded.png
# The status bar's fingerprint, the '@' left out.
capture FP2 region 92 0 90 20 nospace
btc     fingerprint $WORDS $FP2

# Address -> List Addresses -> Receive -> the first address.
press   cw
press   cw
press   cw
press   a
wait    screen ~ "List Addresses"         within 10s
settle  700ms                             within 10s
press   cw
press   a
wait    screen ~ "Receive"                within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "0. bc1q"                within 30s
settle  700ms                             within 10s
mark    screen
press   a
wait    screen changed                    within 30s
settle  700ms                             within 10s
png     krux-dock-address.png
# The address under its QR code, in groups of four over two lines ("0."
# left out).
capture A1 region 30 254 210 18 nospace
capture A2 region 0 271 240 18 nospace
btc     address $WORDS m/84h/0h/0h/0/0 $A1$A2
# And the QR code above it, read off the screen (`drive::qr`'s reader).
capture QA qr
btc     address $WORDS m/84h/0h/0h/0/0 $QA
