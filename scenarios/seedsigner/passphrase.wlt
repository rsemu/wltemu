# SeedSigner on the Raspberry Pi Zero: BIP-39's test mnemonic with a
# passphrase. "abandon x11 about" goes in as a SeedQR (`scan-abandon.inc`);
# on Finalize Seed, "BIP-39 Passphrase" opens SeedSigner's keyboard, where
# "test" is typed with the joystick and KEY3 saves it; Verify Passphrase
# shows it and the fingerprint it changes to; Done gives the seed's options
# under the new fingerprint, and `export-xpub.inc` exports the passphrase
# wallet's native segwit account key.
#
# Checked by code that is not SeedSigner's: the passphrase read back, the
# fingerprint on the seed's options and the key read off the QR code
# (`[<fingerprint>/84h/0h/0h]zpub...`: fingerprint, path and key) against
# the words with the passphrase (`btc fingerprint` and `btc xpub ...
# passphrase test`), and the fingerprint against the words without it.
#
# The keyboard (gui/screens/seed_screens.py, `SeedAddPassphraseScreen`,
# the same from 0.6.0 to 0.8.8): the letters a to z in rows of nine
# (a-i, j-r, s-z), the space, cursor and backspace keys under them, `a`
# selected first; left and right wrap around a row. $MOVES enters "test"
# from there: t is row 3 column 2, e row 1 column 5, s row 3 column 1.
#
#   wltemu script scenarios/seedsigner/passphrase.wlt [--prefix-state DIR]

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include scan-abandon.inc

env     PASSPHRASE test
env     MOVES "down down right press up up right right right press down down left left left left press right press"

# Finalize Seed: BIP-39 Passphrase, under Done.
press   down
settle  500ms                             within 10s
press   press
wait    region 50 10 185 28 ~ "Passphrase" within 30s
settle  500ms                             within 10s
png     seedsigner-passphrase-keyboard.png

# Each step changes the screen (the selection moves, or a letter is added).
# SeedSigner reads the buttons only between its passes of drawing, and a
# press that comes while it is still busy is never read: right after the
# keyboard first shows, and on 0.6.0 for a while after each entry. As a
# person does when nothing happens, a step is pressed again if the screen
# has not changed 3 s after it; a press that is read changes it well
# within that. Then KEY3 saves, the same way.
repeat  19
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
png     seedsigner-passphrase-typed.png
repeat  3
  mark  screen
  press key3
  repeat 30
    run 100ms
    break if screen changed
  end
  break if screen changed
end

# Verify Passphrase: the passphrase in large type and the fingerprint
# without and with it; Edit passphrase selected, Done under it.
wait    region 20 8 200 30 ~ "Verify Passphrase" within 60s
settle  500ms                             within 10s
png     seedsigner-passphrase-verify.png
expect  region 60 60 120 30 ~ "$PASSPHRASE"
press   down
settle  500ms                             within 10s
mark    screen
press   press

# The seed's options, titled with the passphrase wallet's fingerprint.
wait    screen changed                    within 30s
settle  1s                                within 30s
png     seedsigner-passphrase-options.png
capture FPP region 86 10 110 26 nospace
btc     fingerprint $WORDS $FPP passphrase $PASSPHRASE
btc     fingerprint $WORDS $FP

include export-xpub.inc
btc     xpub $WORDS m/84h/0h/0h $XPUB passphrase $PASSPHRASE
