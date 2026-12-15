# Foundation Passport (Batch 2), v2.4.0: from the account screen to the
# first receive address of the Segwit account (Account Tools -> Explore
# Addresses -> Segwit -> Receive, past its notices). The address is read as
# text, three lines of groups of four (alternately black and grey), into
# $AT, and from the QR code its QR key shows into $A.

press   down
press   down
press   select
wait    region 10 55 220 235 ~ "Explore Addresses"     within 10s
press   down
press   down
press   select
wait    region 10 55 220 235 ~ "Wrapped Segwit"        within 10s
press   select
wait    region 10 55 220 235 ~ "change addresses"      within 10s
press   select
wait    region 10 55 220 235 ~ "directional"           within 10s
press   select
wait    region 10 55 220 235 ~ "cannot know"           within 10s
press   select
wait    region 10 55 220 235 ~ "reusing addresses"     within 10s
press   select
wait    region 10 140 220 95 ~ "Receive Address 0"     within 10s
settle  500ms                                          within 10s
capture A1 region 10 178 220 54 line 0 nospace
capture A2 region 10 178 220 54 line 1 nospace
capture A3 region 10 178 220 54 line 2 nospace
env     AT $A1$A2$A3
png     passport-address.png
press   select
capture A qr                                           within 10s
png     passport-address-qr.png
