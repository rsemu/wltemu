# Foundation Passport (Batch 2), v2.4.0: from a blank unit to the account
# screen with BIP-39's test mnemonic "abandon x11 about" imported (Import
# Seed -> Save Seed -> 12 Words), the first backup skipped. Ends at
# `checkpoint passport-batch2-abandon`. As the Founder's
# (scenarios/passport/abandon.inc): each word typed as its phone-keypad
# digits (abandon 2226366, about 22688), the first match read in its bar
# before it is picked.

include setup.inc

env WORDS abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about
btc     mnemonic $WORDS count 12

press   down
press   select
wait    region 10 55 220 235 ~ "import temporarily"    within 10s
press   select
wait    region 10 55 220 30 ~ "Seed Format"            within 10s
press   select
wait    region 10 55 220 235 ~ "predictive text"       within 10s
press   select
wait    region 10 55 220 235 ~ "from the dropdown"     within 10s
press   select
wait    region 10 55 220 30 ~ "Enter word 1 of 12"     within 10s

# The first match is the selected entry, white on a cyan bar: read inside
# the bar.
repeat  11
keytime 100ms 200ms
type    2226366
keytime 100ms 200ms settle 400ms
wait    region 24 142 192 20 ~ "abandon"               within 10s
press   select
end
keytime 100ms 200ms
type    22688
keytime 100ms 200ms settle 400ms
wait    region 24 142 192 20 ~ "about"                 within 10s
press   select

wait    region 10 55 220 235 ~ "repeat words"          within 30s
png     passport-repeat-words.png
press   select
wait    region 10 55 220 235 ~ "imported"              within 60s
press   select
wait    region 10 55 220 235 ~ "create your first"     within 30s
press   back
wait    region 10 55 220 235 ~ "Skip initial backup"   within 10s
press   select
wait    region 10 55 220 235 ~ "configured"            within 30s
press   select
wait    region 10 55 220 235 ~ "Account Tools"         within 30s
checkpoint passport-batch2-abandon
