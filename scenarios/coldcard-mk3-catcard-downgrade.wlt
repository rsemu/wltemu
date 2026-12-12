# CatCard downgraded over USB on the Mk3 board, its image deflated:
# 7.0.0-beta1 is offered 7.0.0-alpha5 as `UpgradePacked` (CatCard
# docs/USB.md, "Deflated, when the device says it can take one": the
# image's length, the block size, then one raw deflate stream per 8 KiB
# block, made by wltemu's `catcard upgrade ... packed` with compcol's
# encoder), and the stock v3.0.6 bootloader installs the older image.
#
# - beta1 from reset to its menu with PIN 12-3456, as in the other CatCard
#   scenarios (checkpoint `catcard-mk3-downgrade-pin`); `Identify`:
#   unlocked, capabilities d2 (UPGRADE_PACKED, 10, among them);
# - a packed offer declaring 16 KiB blocks, more than the device's slab:
#   RetryUncompressed on its first report;
# - alpha5's 872,960 bytes travel as 732,276; the device inflates them
#   block by block into its staging area, checks the signature and
#   answers Ok with what it found: verified, the length, the build time
#   2026-10-05 07:17:17, "7.0.0a5", the dev key, and older than the
#   running image (the last byte, 01). "A downgrade is reported, not
#   refused" (USB.md, session.rs `show_offer`): "Install firmware?" says
#   "older than running" under the version and the key;
# - declined on the device (x): the host hears Declined, unasked, and the
#   question is gone;
# - offered again and accepted (OK): the device reboots, the stock
#   bootloader verifies and installs alpha5 ("Verifying", its red-light
#   "Danger! Caution!"): no anti-downgrade mark is set on this unit (the
#   release images do not set HIGH_WATER in their header's install flags,
#   and nobody raised it), so the bootloader takes the older image;
# - alpha5 asks for the PIN: `Identify` says "7.0.0a5", locked; the PIN
#   chosen under beta1 opens alpha5's menu, and `Identify` says unlocked.
#
# coldcard-mk3-catcard-highwater.wlt is the other half: the mark raised,
# and the same offer then refused.
#
#   wltemu script scenarios/coldcard-mk3-catcard-downgrade.wlt --out /tmp/catcard-downgrade \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-mk3
font       catcard-mk3.glyphs
image      fw:7.0.0-beta1
bootloader fw:3.0.6

run     45s
wait    region 0 0 122 64 ~ "No PIN set"            within 10s
# "No PIN set": PIN 12-3456 chosen (prefix, the anti-phishing words
# accepted, suffix; the same again to confirm), then the login with it.
press ok
run 1s
type 12
run 500ms
press ok
run 2s
press ok
run 2s
type 3456
run 500ms
press ok
run 3s
type 12
run 500ms
press ok
run 3s
press ok
run 2s
type 3456
run 500ms
press ok
run 5s
type 12
run 500ms
press ok
run 3s
press ok
run 2s
type 3456
run 500ms
press ok
run 10s
wait    region 0 0 122 15 ~ "CatCard"               within 10s
checkpoint catcard-mk3-downgrade-pin

# Identify: unlocked (01), capabilities d2 (UPGRADE_PACKED, 10, among
# them), "mk3", "7.0.0b1".
catcard clear  Identify
catcard expect Ok 020001d2036d6b3307372e302e306231 within 5s

# A packed offer whose blocks are larger than the device's 8 KiB slab (16
# KiB declared, for alpha5's 872,960 bytes) is answered RetryUncompressed
# on its first report, before anything is staged (USB.md: "A device whose
# slab is smaller now answers RetryUncompressed before any of it is
# sent").
catcard clear  UpgradePacked 00520d00 00400000
catcard expect clear RetryUncompressed within 5s

# The first offer, deflated: the reply says verified (01), 872,960 bytes,
# built 2026-10-05 07:17:17, "7.0.0a5", the dev key (slot 0) and older
# than the running image (01). The screen says so too, and the person
# declines: the host hears Declined.
catcard upgrade fw:7.0.0-alpha5 packed within 120s
wait    region 0 0 122 64 ~ "Install firmware?"     within 10s
expect  region 0 0 122 64 ~ "7.0.0a5 2026-10-05 07:17"
expect  region 0 0 122 64 ~ "dev key (not genuine)"
expect  region 0 0 122 64 ~ "older than running"
png     downgrade-offer.png
press   x
catcard expect clear Declined within 10s
run     2s
png     downgrade-declined.png
expect  region 0 0 122 64 !~ "Install firmware?"

# Offered again, and accepted: the stock bootloader verifies and installs
# the older image (no anti-downgrade mark is set on this unit), and
# alpha5 asks for the PIN.
catcard upgrade fw:7.0.0-alpha5 packed within 120s
wait    region 0 0 122 64 ~ "older than running"    within 10s
press   ok
wait    region 0 0 122 64 ~ "Verifying"             within 30s
wait    region 0 0 122 64 ~ "Danger! Caution!"      within 60s
wait    region 0 0 122 64 ~ "PIN prefix"            within 90s
png     downgrade-alpha5-pin.png
diag
catcard clear  Identify
catcard expect Ok 020000d2036d6b3307372e302e306135 within 5s

# The PIN chosen under beta1 opens alpha5: its menu, and unlocked.
type 12
run 500ms
press ok
run 3s
press ok
run 2s
type 3456
run 500ms
press ok
run 10s
wait    region 0 0 122 15 ~ "CatCard"               within 10s
expect  region 0 15 122 15 ~ "New"
png     downgrade-alpha5-menu.png
catcard clear  Identify
catcard expect Ok 020001d2036d6b3307372e302e306135 within 5s
