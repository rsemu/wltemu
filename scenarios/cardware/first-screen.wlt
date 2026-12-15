# Cardware: a factory-fresh unit boots to its onboarding screen, and the
# buttons move its selection.
#
# Cardware publishes no image: build v1.0.0 first (docs/wallets/cardware.md,
# tools/cardware/build.sh writes fw/cardware/cardware-v1.0.0.bin), then
#
#   wltemu script scenarios/cardware/first-screen.wlt
#
# The OPTIGA is factory-fresh (its data objects read zeros), so the
# firmware takes the unit for an unset one. About 4.4 s of virtual time to
# the screen, half a host minute.

model   cardware
image   ../../fw/cardware/cardware-v1.0.0.bin
font    cardware.glyphs

wait    region 0 32 128 10 ~ "Please select"      within 15s
settle  300ms                                     within 5s
png     cardware-onboarding.png
expect  region 0 2 128 19 ~ "CARDWARE"
expect  region 0 42 128 10 ~ "entropy creation"
expect  region 0 52 128 10 ~ "method or restore"
# The four ways in, Video selected (cream on orange).
expect  region 0 72 128 22 ~ "Video"
expect  region 0 94 128 22 ~ "Dice D20"
expect  region 0 116 128 22 ~ "Dice D6"
expect  region 0 138 128 22 ~ "Restore"
# The selection is an orange bar (FF8614 on the panel) on cream (FFE7A6).
expect  region 0 73 128 2 colour FF8614 8
expect  region 0 95 128 2 colour FFE7A6 8

# Down: Dice D20 is selected. Up twice: round to Restore.
mark    screen
press   down
wait    screen changed                            within 2s
settle  200ms                                     within 5s
png     cardware-onboarding-d20.png
expect  region 0 73 128 2 colour FFE7A6 8
expect  region 0 95 128 2 colour FF8614 8
press   up
press   up
settle  200ms                                     within 5s
png     cardware-onboarding-restore.png
expect  region 0 95 128 2 colour FFE7A6 8
expect  region 0 139 128 2 colour FF8614 8
