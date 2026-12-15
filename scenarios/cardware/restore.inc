# Cardware, factory-fresh, restored from "abandon" x 23 "art" with PIN
# 1234, power-cycled and unlocked: ends on the main menu (SCAN selected),
# `checkpoint cardware-restored`. Shared by restore.wlt and sign.wlt.
#
# Restore takes each word as its first letter, its second letter and then
# the word among the BIP-39 words that begin so, each on up/down and ok.
# The letters stay where they were left from one word to the next (main.cpp,
# `restore_seed_screen` resets them only on entering the screen), so after
# the first "ab" every "abandon" is three oks (a, b, the first "ab" word), and
# "art" is sixteen downs from b to r and fourteen from "arch" to "art".
# Every press redraws most of the screen: 8 to 10 host minutes.

model   cardware
image   ../../fw/cardware/cardware-v1.0.0.bin
font    cardware.glyphs

env     WORDS "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art"

wait    region 0 32 128 10 ~ "Please select"      within 15s
settle  300ms                                     within 5s
# Up from Video rounds to Restore.
press   up
press   ok
wait    region 0 27 128 10 ~ "Enter word #1"      within 2s
settle  200ms                                     within 5s
# Word 1: a, b, then "abandon", the first of the "ab" words.
press   ok
press   down
press   ok
press   ok
expect  region 0 27 128 10 ~ "Enter word #2"
repeat 22
  press ok
  press ok
  press ok
end
expect  region 0 27 128 10 ~ "Enter word #24"
press   ok
repeat 16
  press down
end
press   ok
repeat 14
  press down
end
expect  region 0 65 128 18 ~ "art"
# The 24 words check out: the PIN is next.
press   ok
wait    region 0 25 128 10 ~ "Choose pin:"        within 3s
settle  300ms                                     within 5s

# PIN 1234: each digit starts at X, and up from X gives 0.
press   up
press   up
press   ok
repeat 3
  press up
end
press   ok
repeat 4
  press up
end
press   ok
repeat 5
  press up
end
press   ok
expect  region 0 60 128 18 ~ "1234XXXX"
press   ok
press   ok
press   ok
press   ok
wait    region 0 25 128 10 ~ "Confirm pin:"       within 3s
settle  300ms                                     within 5s
press   up
press   up
press   ok
repeat 3
  press up
end
press   ok
repeat 4
  press up
end
press   ok
repeat 5
  press up
end
press   ok
press   ok
press   ok
press   ok
press   ok
# The seed goes into the OPTIGA encrypted under the PIN, with the account
# key and the first address.
wait    region 0 55 128 10 ~ "Wallet setup"       within 10s
expect  region 0 85 128 10 ~ "your device by"
expect  region 0 95 128 10 ~ "unplugging."
png     cardware-setup-done.png

# Unplugged and plugged in again: the PIN (on start by default).
power   cycle
wait    region 0 25 128 10 ~ "Enter pin:"         within 15s
settle  300ms                                     within 5s
press   up
press   up
press   ok
repeat 3
  press up
end
press   ok
repeat 4
  press up
end
press   ok
repeat 5
  press up
end
press   ok
press   ok
press   ok
press   ok
press   ok
wait    region 0 24 128 18 ~ "SCAN"               within 5s
settle  300ms                                     within 5s
expect  region 0 69 128 18 ~ "ADDRESS"
checkpoint cardware-restored
