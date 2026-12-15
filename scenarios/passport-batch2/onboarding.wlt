# Foundation Passport (Batch 2), v2.4.0: create a new 12-word seed on the
# device, as the Founder's `scenarios/passport/onboarding.wlt`: a blank
# card in, Create New Seed -> 12 Words; the 20-digit Backup Code read off
# the screen and typed back for its quiz; the encrypted backup written to
# the card (`/sd/backups/<fingerprint>-backup-001.7z`); the 12 words viewed
# and read off the screen. Then checked, independently (wltemu's btc
# steps): the words are a valid BIP-39 mnemonic, the About page's
# fingerprint is theirs, and so is the first receive address, read as text
# and from its QR code.
#
#   wltemu script scenarios/passport-batch2/onboarding.wlt [--prefix-state DIR]

include setup.inc

card    insert blank
press   select
wait    region 40 60 160 25 ~ "Seed Length"            within 10s
press   select
wait    region 10 55 220 235 ~ "word seed phrase"      within 10s
press   select
wait    region 10 55 220 235 ~ "create your first"     within 60s
press   select
wait    region 10 55 220 235 ~ "show you the Backup"   within 10s
press   select
wait    region 10 55 220 235 ~ "security"              within 10s
press   select
wait    region 10 55 220 235 ~ "physical access"       within 10s
press   select

wait    region 40 60 160 25 ~ "Backup Code"            within 10s
settle  500ms                                          within 10s
png     passport-backup-code.png
capture C1 region 14 104 212 18 nospace
capture C2 region 14 140 212 18 nospace
capture C3 region 14 177 212 18 nospace
capture C4 region 14 214 212 18 nospace
capture C5 region 14 251 212 18 nospace
press   select
wait    region 10 55 220 235 ~ "Code correctly"        within 10s
press   select
keytime 100ms 200ms
type    $C1
type    $C2
type    $C3
type    $C4
type    $C5
keytime 100ms 200ms settle 400ms
press   select
wait    region 10 55 220 235 ~ "correctly!"            within 10s
press   select
wait    region 10 55 220 235 ~ "-backup-001.7z"        within 60s
png     passport-backup-saved.png
card    expect backups/*-backup-001.7z
press   select

wait    region 10 55 220 235 ~ "view them now"         within 10s
press   select
# The words in two columns of six, each number in cyan before its word.
wait    region 122 58 108 215 ~ "12"                   within 10s
settle  500ms                                          within 10s
png     passport-words.png
capture WORDS region 14 58 104 215 words
append  WORDS region 122 58 108 215 words
btc     mnemonic $WORDS count 12
press   select
wait    region 10 55 220 235 ~ "created"               within 30s
press   select
wait    region 10 55 220 235 ~ "configured"            within 30s
press   select
wait    region 10 55 220 235 ~ "Account Tools"         within 30s

include about.inc
btc     fingerprint $WORDS $FP
include address.inc
btc     address $WORDS m/84'/0'/0'/0/0 $AT
btc     address $WORDS m/84'/0'/0'/0/0 $A
