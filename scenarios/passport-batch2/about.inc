# Foundation Passport (Batch 2), v2.4.0: from the account screen to
# Settings (left of the account) -> Device -> About, the master fingerprint
# read into $FP, and back to the account screen. As the Founder's
# (scenarios/passport/about.inc), on this board's screens.

press   left
wait    region 10 55 220 235 ~ "Backup"                within 10s
press   select
wait    region 10 55 220 235 ~ "Change PIN"            within 10s
repeat  5
press   down
end
press   select
# A scroll bar runs down the right of the About page: read left of it.
wait    region 12 70 202 220 ~ "Master Fingerprint"    within 10s
settle  500ms                                          within 10s
capture FP region 12 92 202 16 nospace
png     passport-about.png
press   back
press   back
wait    region 10 55 220 235 ~ "Backup"                within 10s
# Settings is a top-level page (its back key is the power-off): right
# goes back to the account.
press   right
wait    region 10 55 220 235 ~ "Account Tools"         within 10s
