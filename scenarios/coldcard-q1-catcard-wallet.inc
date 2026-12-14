# CatCard 7.0.0-beta1 on the Coldcard Q board (the 1.5.3Q factory
# bootloader): from reset to a wallet, shared by coldcard-q1-catcard.wlt and
# coldcard-q1-catcard-allow.wlt (these steps and their timings are what
# draws WORDS from the seeded TRNGs, so both make the same wallet), with
# checkpoints after the PIN and at the end (docs/automation.md, "Prefix
# states").
#
# "No PIN set" at 60 s, PIN 12-3456 chosen (the anti-phishing words for 12
# are "carry vast"), confirmed, the login; New wallet -> 12 words -> the
# entropy screens -> "Entropy OK" -> the words, read off the LCD left of
# the noise art (x < 250) and checked as BIP-39 -> the quiz, answered with
# `nth` -> "Wallet created" -> the menu, whose status bar names the wallet
# by the words' fingerprint. Sets WORDS.
#
# The including scenario names the model, image, bootloader and font.

include coldcard-q1-catcard-pin.inc
include coldcard-q1-catcard-new.inc
checkpoint catcard-q1-wallet
