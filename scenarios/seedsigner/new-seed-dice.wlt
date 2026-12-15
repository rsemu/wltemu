# SeedSigner on the Raspberry Pi Zero: a new seed from 50 rolls of a die.
# Tools -> New seed (dice) -> 12 words (50 rolls); each roll entered on
# SeedSigner's dice keypad with the joystick; then the twelve words, four
# a page, read off the screen; the backup test skipped; the fingerprint on
# Finalize Seed.
#
# SeedSigner makes the words from the SHA-256 of the rolls as a string of
# digits, its first 16 bytes for 12 words (helpers/mnemonic_generation.py,
# `generate_mnemonic_from_dice`, MIT): the same as Krux, so the rolls of
# scenarios/krux/new-mnemonic-dice.wlt give the same mnemonic here.
#
# Checked by code that is not SeedSigner's: the words read off the screen
# are a valid mnemonic, and they and the expected mnemonic (BIP-39 of the
# SHA-256 of the roll string, computed outside the emulator) have the
# fingerprint the device shows.
#
#   wltemu script scenarios/seedsigner/new-seed-dice.wlt [--prefix-state DIR]

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include boot.inc

# SHA-256 of the 50 ASCII digits:
# b9c03e2956586c66e16f0d4096610ed693dc9af219cd07e946e13f6bfb2c1e76, whose
# first 16 bytes are this mnemonic (Python's hashlib and BIP-39's list).
env     ROLLS  13556125554556454215113141646324333465616315533426
env     EXPECT "right acid medal protect man cricket mad ticket dog reason dry property"

# The keypad: the six faces in two rows of three (1 2 3 / 4 5 6), a
# backspace under them, the selection starting on 1 and staying on the
# face last entered; left and right wrap around a row. $MOVES is the
# joystick path that enters $ROLLS from there (one step down or up to the
# face's row, one step left or right to its column, then press), worked
# out from the layout outside the emulator: 106 steps.
env     MOVES "press left press down left press press right press up right press right press down press press press left press right press press right press right press right press left press up right press left press down right press up left press press left press right press down press up press down left press right press left press up press left press down left press up left press press press down right press left press left press right press up right press down left press up press right press down right press press up right press press down right press up right press down right press"

# Tools (bottom left) -> New seed (dice), its second entry -> 12 words.
# Before 0.8.0, Home is drawn while a background thread still imports
# embit and the views, and the button loop runs in the gaps it leaves: a
# direction can be read just before its release, whose callback (it
# unlocks the next click) then runs before the loop locks it, and the
# click is not taken; the next release unlocks it again. As a person does
# when nothing happens, the click is pressed again until Tools shows.
press   down
wait    screen changed                    within 5s
settle  500ms                             within 10s
repeat  4
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 ~ "Tools"
  end
  break if region 50 10 185 28 ~ "Tools"
end
wait    region 50 10 185 28 ~ "Tools"     within 1s
settle  500ms                             within 10s
press   down
settle  500ms                             within 10s
press   press
wait    region 50 10 185 28 ~ "Mnemonic Length" within 10s
settle  500ms                             within 10s
expect  region 14 167 212 27 ~ "12 words (50 rolls)"
press   press
wait    region 50 10 185 28 ~ "Dice Roll 1/50" within 10s
settle  500ms                             within 10s
png     seedsigner-dice-keypad.png

# Each step changes the screen (the selection moves, or a roll is added).
# SeedSigner reads the buttons only between its passes of drawing, and a
# press that comes while it is still busy is never read: right after the
# keypad first shows, and on 0.6.0 for a while after each entry. As a
# person does when nothing happens, a step is pressed again if the screen
# has not changed 3 s after it; a press that is read changes it well
# within that.
repeat  106
  nth   K "$MOVES" $N
  repeat 3
    mark  screen
    press $K
    repeat 30
      run 100ms
      break if screen changed
    end
    break if screen changed
  end
  expect screen changed
  run   500ms
end

# A dire warning ("I understand"; "I Understand" on 0.8.0 and 0.6.0),
# then the words, four a page, numbered. Both pulse a red frame and never
# settle: each is waited for by its text. The pulse keeps SeedSigner
# drawing, and on 0.6.0 a press can come while it does and not be read:
# each page's press is made again if the page has not gone 10 s later.
wait    region 14 203 212 27 ~ "nderstand" within 60s
run     500ms
png     seedsigner-dice-warning.png
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 14 203 212 27 !~ "nderstand"
  end
  break if region 14 203 212 27 !~ "nderstand"
end
wait    region 50 10 185 28 ~ "Seed Words: 1/3" within 30s
run     2s
png     seedsigner-dice-words1.png
capture NEW region 97 45 136 150 words
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Seed Words: 1/3"
  end
  break if region 50 10 185 28 !~ "Seed Words: 1/3"
end
wait    region 50 10 185 28 ~ "Seed Words: 2/3" within 30s
run     2s
append  NEW region 97 45 136 150 words
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Seed Words: 2/3"
  end
  break if region 50 10 185 28 !~ "Seed Words: 2/3"
end
wait    region 50 10 185 28 ~ "Seed Words: 3/3" within 30s
run     2s
append  NEW region 89 45 144 150 words
btc     mnemonic "$NEW" count 12
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Seed Words: 3/3"
  end
  break if region 50 10 185 28 !~ "Seed Words: 3/3"
end

# The backup test: skipped. Finalize Seed shows the fingerprint.
wait    region 14 167 212 27 ~ "Verify"   within 30s
settle  500ms                             within 10s
press   down
wait    region 14 204 212 27 ~ "Skip"     within 10s
settle  500ms                             within 10s
press   press
wait    screen ~ "Finalize Seed"          within 30s
settle  500ms                             within 10s
png     seedsigner-dice-finalize.png
capture FP region 94 92 98 24 nospace
btc     fingerprint "$NEW" $FP
btc     fingerprint "$EXPECT" $FP
