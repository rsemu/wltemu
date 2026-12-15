# SeedSigner on the Raspberry Pi Zero, from power-on with a freshly written
# SeedSigner OS card to the home menu: Linux boots off the card, the
# application starts, shows its splash and settles on Home (Scan, Seeds,
# Tools, Settings), Scan selected. Shared by the SeedSigner scenarios
# (`include boot.inc`), ending at `checkpoint seedsigner-home`.
#
# Buttons: the HAT's joystick (up, down, left, right, press) and KEY1-KEY3.
# SeedSigner polls them from Python every 10 ms while it waits for one, and
# not while it draws, so each press waits for its screen to settle first
# (docs/wallets/seedsigner.md, *Buttons*).

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

# The kernel, the initramfs, Python, the splash: about 22 s of virtual time.
wait    screen ~ "Home"                   within 90s
settle  1s                                within 10s
checkpoint seedsigner-home
