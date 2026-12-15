# Krux on the Maix Cube: load the BIP-39 test mnemonic through the camera,
# as a QR code of its words, and check the fingerprint and the first
# native-segwit receive address it shows against the words.
#
# The real boot chain (boot ROM, Kboot, MaixPy) from a freshly flashed NOR
# to the loaded wallet is `load-abandon.inc`. The font is learned from this
# board's screens (`krux-m5stickv.glyphs`, kept out of the repository:
# docs/automation.md, "Reading text"); docs/wallets/krux.md has how.
#
# The words are BIP-39's test mnemonic "abandon x11 about" (BIP-39 test
# vectors, all-zero entropy): master fingerprint 73c5da0a, first BIP-84
# address bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu. Both are read off the
# screen and checked by `btc` steps, not compared with constants.
#
#   wltemu script scenarios/krux-cube/restore-camera.wlt
#
# About 16 s of virtual time (21 s on the Cube, whose buttons each wait
# for a still screen).

model   krux-cube
image   fw:26.11.0
font    krux-m5stickv.glyphs

include load-abandon.inc
png     krux-cube-loaded.png
# The status bar's fingerprint, the '@' left out.
capture FP2 region 92 0 90 15 nospace
btc     fingerprint $WORDS $FP2

# Address -> List Addresses -> Receive -> the first address.
press   b
settle  700ms                             within 10s
press   b
settle  700ms                             within 10s
press   b
settle  700ms                             within 10s
press   a
wait    screen ~ "List Addresses"         within 10s
settle  700ms                             within 10s
press   b
settle  700ms                             within 10s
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
png     krux-cube-address.png
# On the Cube's 240 x 240 the address's QR code fills the screen and Krux
# draws no text under it: the address is read from the code
# (`drive::qr`'s reader).
capture QA qr
btc     address $WORDS m/84h/0h/0h/0/0 $QA
