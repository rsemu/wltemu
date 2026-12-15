# Krux on the Maix Dock: a new mnemonic from the camera's entropy. New
# Mnemonic -> Via Camera -> 12 words; the camera sees a picture of random
# colours (`camera noise`, the same every run), Krux rates its entropy,
# hashes the snapshot and makes the words of the hash's first 16 bytes. The
# words and the fingerprint are read off the screen, the words checked as a
# BIP-39 mnemonic and against the fingerprint, then the wallet is loaded and
# its first receive address, read off the screen, checked against them.
#
# The words are whatever the snapshot hashes to, so they are not compared
# with constants: every check is between what the screen shows and what
# BIP-39 / BIP-32 / BIP-84 make of it.
#
#   wltemu script scenarios/krux-dock/new-mnemonic-camera.wlt [--prefix-state DIR]

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc

# New Mnemonic (the second entry) -> Via Camera -> 12 words.
press   cw
settle  700ms                             within 10s
press   a
wait    screen ~ "Via Camera"             within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "12 words"               within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "Proceed?"               within 10s
settle  700ms                             within 10s
expect  screen ~ "entropy to"

# The scene, then Proceed: the preview rates it; ENTER takes the snapshot.
camera  noise
press   a
wait    screen ~ "Good"                   within 20s
png     krux-dock-entropy-preview.png
press   a
wait    screen ~ "bits/px"                within 30s
settle  700ms                             within 10s
png     krux-dock-entropy-shannon.png
press   a
wait    screen ~ "snapshot:"              within 10s
settle  700ms                             within 10s
camera  none
press   a

# The new words, with the fingerprint; the twelfth sits under the Go
# button, which hides the end of a long word (four letters name it).
wait    screen ~ "BIP39 Mnemonic"         within 30s
settle  700ms                             within 10s
png     krux-dock-new-words.png
capture NEW region 0 44 240 236 words
btc     mnemonic "$NEW" count 12
capture FP region 92 20 90 18 nospace
btc     fingerprint "$NEW" $FP

# Go, then Continue on the wallet card: the wallet loads.
press   a
wait    screen ~ "Continue"               within 30s
settle  700ms                             within 10s
expect  region 12 12 216 76 ~ "No Passphrase"
capture FP2 region 92 12 90 14 nospace
btc     fingerprint "$NEW" $FP2
press   a
wait    screen ~ "Backup Mnemonic"        within 60s
settle  700ms                             within 10s
png     krux-dock-new-loaded.png

# Address -> List Addresses -> Receive -> the first address, as text and
# as its QR code (restore-camera.wlt's steps).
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
png     krux-dock-new-address.png
capture A1 region 30 254 210 18 nospace
capture A2 region 0 271 240 18 nospace
btc     address "$NEW" m/84h/0h/0h/0/0 $A1$A2
capture QA qr
btc     address "$NEW" m/84h/0h/0h/0/0 $QA
