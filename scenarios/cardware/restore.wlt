# Cardware: restore a 24-word seed, set the PIN, unplug, unlock, and read
# the account key and the first address off ADDRESS.
#
#   tools/cardware/build.sh v1.0.0
#   wltemu script scenarios/cardware/restore.wlt
#
# The words are "abandon" x 23 "art"; the device derives the BIP-84
# account (m/84'/0'/0') and its first receive address itself and keeps
# them in the OPTIGA. Both are read off the screen and checked against the
# words, independently of the device (`btc xpub`, `btc address`).

include restore.inc

press   down
press   down
press   ok
wait    region 0 28 128 10 ~ "ZPUB: zpub6qTBTNft" within 3s
png     cardware-address.png
# "ZPUB: <account zpub>:<master fingerprint>", 18 characters a line.
expect  region 0 38 128 10 ~ "BzVTjgVcSUw7vW5N1K"
expect  region 0 48 128 10 ~ "QbV93Jnrw314RHGkCk"
expect  region 0 58 128 10 ~ "Sx4vk6nEWH1MJfReXi"
expect  region 0 68 128 10 ~ "2WThvuDRiRpyT7cDoa"
expect  region 0 78 128 10 ~ "kEcZMQ1iZPgfJgQrcV"
expect  region 0 88 128 10 ~ "MR4aJWh6S:5436d724"
expect  region 0 115 128 10 ~ "ADDR: bc1qzmtrqsfu"
expect  region 0 125 128 10 ~ "af6l6kkcsseumq26uk"
expect  region 0 135 128 10 ~ "aphfj9skkug6"
btc     xpub "$WORDS" m/84h/0h/0h zpub6qTBTNftBzVTjgVcSUw7vW5N1KQbV93Jnrw314RHGkCkSx4vk6nEWH1MJfReXi2WThvuDRiRpyT7cDoakEcZMQ1iZPgfJgQrcVMR4aJWh6S
btc     fingerprint "$WORDS" 5436d724
btc     address "$WORDS" m/84h/0h/0h/0/0 bc1qzmtrqsfuaf6l6kkcsseumq26ukaphfj9skkug6

# Back to the menu.
press   back
wait    region 0 24 128 18 ~ "SCAN"               within 3s
