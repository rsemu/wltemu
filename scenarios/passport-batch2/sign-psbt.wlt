# Foundation Passport (Batch 2), v2.4.0: sign a PSBT from the microSD card
# with the "abandon x11 about" wallet (`abandon.inc`), as the Founder's
# `scenarios/passport/sign-psbt.wlt` does with the same `unsigned.psbt`: one
# P2WPKH input of 100 000 sat at the wallet's first receive address, 60 000
# to BIP-173's example address, 39 000 of change to the wallet's first
# change address, 1 000 of fee. The device verifies the change as its own,
# shows output, change and fee, signs, and writes
# `unsigned-signed-001.psbt`; the destination and amounts are read off the
# review, and the signed PSBT is finalized and checked under Bitcoin Core's
# script rules (wltemu's btc steps), never by Foundation's software.

include abandon.inc

card    put unsigned.psbt ../passport/unsigned.psbt
press   down
press   select
wait    region 70 55 130 30 ~ "microSD"                within 10s
wait    region 50 106 170 22 ~ "unsigned.psbt"         within 10s
press   select

wait    region 10 90 220 160 ~ "Destination"           within 30s
settle  500ms                                          within 10s
expect  region 10 90 220 160 ~ "0.00060000 BTC"
capture D1 region 10 196 220 54 line 0 nospace
capture D2 region 10 196 220 54 line 1 nospace
capture D3 region 10 196 220 54 line 2 nospace
env     DEST $D1$D2$D3
png     passport-sign-output.png
press   down
press   down
press   down
press   select
wait    region 10 90 220 40 ~ "Change Amount"          within 10s
expect  region 10 90 220 40 ~ "0.00039000 BTC"
press   select
wait    region 10 90 220 160 ~ "Destination"           within 10s
expect  region 10 90 220 160 ~ "0.00039000 BTC"
press   down
press   down
press   down
press   select
wait    region 10 90 220 40 ~ "Network Fee"            within 10s
expect  region 10 90 220 40 ~ "0.00001000 BTC"
png     passport-sign-fee.png
press   select
wait    region 10 55 220 235 ~ "Sign transaction"      within 10s
press   select
wait    region 10 160 205 60 ~ "signature"             within 120s
png     passport-sign-done.png

card    expect unsigned-signed-001.psbt                within 10s
card    get unsigned-signed-001.psbt signed.psbt
host    run cat "$WLT_OUT/signed.psbt"
capture SIGNED host output
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays $DEST 60000 bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el 39000
