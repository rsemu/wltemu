# Foundation Passport (Batch 2), v2.4.0: from a blank unit to the seed menu
# (Create New Seed / Import Seed / Restore Backup). Shared by the Batch 2
# scenarios (`include setup.inc`); ends at `checkpoint
# passport-batch2-seed-menu` with "Create New Seed" selected.
#
# The same flow as the Founder's Edition's (scenarios/passport/setup.inc),
# on the colour screen: the welcome screens, Manual Setup (not Envoy), the
# Terms of Use, the PIN 123456 set twice (the firmware stores it in the
# ATECC608A), the firmware update declined. The keys are the catalog's,
# each the key the firmware's own key table makes of its pin (`select` the
# check key, `back` the X / back key; machines/passport-batch2.board).
#
# Text is read in the card (region 10 55 220 235, grey on white) with
# `passport-batch2.glyphs`, learned from this board's screens (`wltemu
# glyphs learn`, docs/automation.md; kept out of the repository). A
# selected entry is a cyan bar with white text that the reader does not
# take for a highlight bar, so the scenarios wait for an entry that is not
# selected.

model   passport-batch2
image   fw:2.4.0
font    passport-batch2.glyphs
# A page takes a key once its slide-in is over: after each key, wait for a
# still screen (a blinking cursor caps that wait at 5 s, not an error).
keytime 100ms 200ms settle 400ms

wait    region 10 55 220 235 ~ "Welcome to Passport"    within 10s
png     passport-welcome.png
press   select
# "Make sure you are in a quiet and secure place" comes next in the later
# releases; the earlier ones go straight to the setup choice.
repeat  1
break if region 10 55 220 235 ~ "Manual Setup"
wait    region 10 55 220 235 ~ "quiet and secure"       within 10s
press   select
end
wait    region 10 55 220 235 ~ "Manual Setup"           within 10s
press   down
press   select
wait    region 10 55 220 235 ~ "Manual setup is for"    within 10s
press   select
wait    region 10 55 220 235 ~ "setup guide"            within 10s
press   select
wait    region 10 55 220 235 ~ "Terms of Use"           within 10s
press   select
# The releases before v2.4.0 ask here for the supply-chain Security Check:
# a QR code from Foundation's validation service, signed by Foundation for
# a unit it provisioned. Nothing an emulated unit can answer, and the flow
# has no way past it (Foundation's setup guide documents no skip; v2.4.0
# removed the step). Stop with that said, rather than time out.
repeat  1
break if region 10 55 220 235 ~ "time to set"
wait    region 10 55 220 235 ~ "tampered"               within 10s
fail    the supply-chain Security Check needs an answer signed by Foundation (the releases before v2.4.0; docs/wallets/passport.md)
end
wait    region 10 55 220 235 ~ "time to set"            within 10s
press   select
wait    region 10 55 220 235 ~ "no way to"              within 10s
press   select
checkpoint passport-batch2-pin-intro
wait    region 10 55 220 235 ~ "Please record your"     within 10s
press   select
wait    region 10 55 220 30 ~ "Enter PIN"               within 10s
type    123456
press   select
wait    region 10 55 220 30 ~ "Confirm PIN"             within 10s
type    123456
press   select
wait    region 10 55 220 235 ~ "set successfully"       within 60s
press   select
wait    region 10 55 220 235 ~ "update Passport"        within 10s
press   back
wait    region 10 55 220 235 ~ "earliest convenience"   within 10s
press   select
wait    region 10 55 220 235 ~ "import a wallet seed"   within 10s
press   select
wait    region 10 55 220 235 ~ "Restore Backup"         within 10s
checkpoint passport-batch2-seed-menu
