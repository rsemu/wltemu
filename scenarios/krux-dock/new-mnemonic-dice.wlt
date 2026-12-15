# Krux on the Maix Dock: a new mnemonic from 50 rolls of a six-sided die.
# New Mnemonic -> Via D6 -> 12 words; each roll typed on Krux's keypad with
# the buttons (a loop over $ROLLS), then Go. Krux shows the rolls, their
# Shannon entropy and the SHA-256 of the rolls as text; the words are
# BIP-39's for the first 16 bytes of that hash (Krux's dice_rolls.py, MIT).
#
# Checked by code that is not Krux's: the words read off the screen are a
# valid mnemonic, they and the expected mnemonic (BIP-39 of SHA-256 of the
# roll string, computed outside the emulator: below) have the fingerprint
# the device shows, and the first receive address on the screen is the
# words' BIP-84 address.
#
#   wltemu script scenarios/krux-dock/new-mnemonic-dice.wlt [--prefix-state DIR]

model   krux-dock
image   fw:26.11.0
font    krux-240x320.glyphs

include boot.inc

# 50 rolls (the 12-word minimum for a D6): 126 bits of Shannon entropy by
# Krux's measure (its floor is 128 - 2) and no arithmetic pattern, so no
# "Proceed anyway?" warning. SHA-256 of the 50 ASCII digits:
# b9c03e2956586c66e16f0d4096610ed693dc9af219cd07e946e13f6bfb2c1e76, whose
# first 16 bytes are this mnemonic (Python's hashlib and BIP-39's word
# list).
env     ROLLS  13556125554556454215113141646324333465616315533426
env     EXPECT "right acid medal protect man cricket mad ticket dog reason dry property"

# New Mnemonic (the second entry) -> Via D6 (the third) -> 12 words.
press   cw
settle  700ms                             within 10s
press   a
wait    screen ~ "Via Camera"             within 10s
settle  700ms                             within 10s
press   cw
settle  700ms                             within 10s
press   cw
settle  700ms                             within 10s
expect  screen ~ "Via D6"
press   a
wait    screen ~ "12 words"               within 10s
settle  700ms                             within 10s
press   a
wait    screen ~ "Proceed?"               within 10s
settle  700ms                             within 10s
expect  screen ~ "at least 50"
press   a
wait    screen ~ "Rolls: 0"               within 10s
settle  700ms                             within 10s
png     krux-dock-dice-keypad.png

# The keypad: 1 to 6, then <, Esc and Go, in a 3 x 3 grid; each roll
# starts a fresh keypad on "1". The power button (previous) wraps to Go,
# then D presses of B (next) land on D, and A enters it. Each new keypad
# is given a full second of still screen before the next press: Krux
# drops a press that ends before it starts waiting for one (it clears
# the buttons' latched events first), and MaixPy's 100 ms power-key
# poll loses a press released in one tick after the 18th roll, from
# 971 to 1070 ms after the A press (docs/wallets/krux.md).
repeat  50
  char  D $ROLLS $N
  press ccw
  settle 300ms                            within 10s
  repeat $D
    press cw
    settle 300ms                          within 10s
  end
  press a
  wait  screen ~ "Rolls: $N"              within 10s
  settle 1s                               within 10s
end
png     krux-dock-dice-rolled.png
expect  screen ~ "Rolls: 50"
expect  screen ~ "6315533426"
checkpoint krux-dock-dice-rolled

# Go: the rolls, as Krux took them, in a grey panel (read inside it), then
# its menu: Stats for Nerds first.
press   ccw
settle  300ms                             within 10s
press   a
wait    screen ~ "Generate Mnemonic"      within 10s
settle  700ms                             within 10s
png     krux-dock-dice-rolls.png
expect  region 8 41 224 14 ~ "135561255545564542151131416"
expect  region 8 56 224 14 ~ "46324333465616315533426"

# Stats for Nerds, then the hash of the rolls.
press   a
wait    screen ~ "entropy"                within 10s
settle  700ms                             within 10s
png     krux-dock-dice-stats.png
expect  screen ~ "126"
press   a
wait    screen ~ "SHA256"                 within 10s
settle  700ms                             within 10s
png     krux-dock-dice-sha256.png
expect  screen ~ "b9c03e2956586c66e16f0d40966"
expect  screen ~ "10ed693dc9af219cd07e946e13f"
expect  screen ~ "6bfb2c1e76"
press   a

# The new words, with the fingerprint (new-mnemonic-camera.wlt's regions;
# the twelfth read 14 rows high: "property" hangs below the 12 of the
# camera scenario's region).
wait    screen ~ "BIP39 Mnemonic"         within 30s
settle  700ms                             within 10s
png     krux-dock-dice-words.png
capture NEW region 0 44 240 236 words
btc     mnemonic "$NEW" count 12
capture FP region 92 20 90 18 nospace
btc     fingerprint "$NEW" $FP
btc     fingerprint "$EXPECT" $FP

# Go, then Continue on the wallet card: the wallet loads.
press   a
wait    screen ~ "Continue"               within 30s
settle  700ms                             within 10s
expect  region 12 12 216 76 ~ "No Passphrase"
capture FP2 region 92 12 90 14 nospace
btc     fingerprint "$EXPECT" $FP2
press   a
wait    screen ~ "Backup Mnemonic"        within 60s
settle  700ms                             within 10s

# Address -> List Addresses -> Receive -> the first address, as text and
# as its QR code.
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
png     krux-dock-dice-address.png
capture A1 region 30 254 210 18 nospace
capture A2 region 0 271 240 18 nospace
btc     address "$EXPECT" m/84h/0h/0h/0/0 $A1$A2
capture QA qr
btc     address "$EXPECT" m/84h/0h/0h/0/0 $QA
