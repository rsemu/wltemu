# CatCard on the Mk3 board: pairing refused after abandoned handshakes
# (CatCard docs/USB.md, "The encrypted channel (`ncry` v2)", "Attempts are
# limited"; `ncry::PairGuard`). A relay facing the device learns the
# device's code as soon as it holds the device's key, so it could drop
# every key whose code does not match and ask for another. CatCard charges
# every device key a five-second cooldown, counts a handshake dropped
# before its reveal as abandoned, and after three blocks pairing until the
# person at the device acknowledges it.
#
# - beta1 from reset to its menu with PIN 12-3456, the same steps as
#   coldcard-mk3-catcard-pair.wlt (checkpoint `catcard-mk3-pin`);
# - a `PairCommit` in the clear gets the device's key (Ok); another at
#   once is `Busy` (the cooldown), and still 6 s later (the cooldown
#   counts the core's cycles, which stop while it sleeps);
# - three handshakes dropped unrevealed: the first replaced by a new
#   `PairCommit`, the second ended by `PairAbort`, the third answered with
#   a reveal that misses its commitment (`BadRequest`);
# - the screen: "Pairing blocked / 3 pairing attempts / abandoned. OK =
#   allow again", and the next `PairCommit` is `Refused` with "pairing
#   blocked: acknowledge it on the device"; the log says so;
# - OK on the device dismisses it, and an honest pairing (the code read
#   off the OLED and compared with the host's) goes through: a sealed
#   `Ping` is answered sealed.
#
#   wltemu script scenarios/coldcard-mk3-catcard-blocked.wlt --out /tmp/catcard-blocked \
#       [--prefix-state ~/.cache/wltemu/prefix]

model      coldcard-mk3
image      fw:7.0.0-beta1
bootloader fw:3.0.6
font       catcard-mk3.glyphs

# The same steps as coldcard-mk3-catcard-pair.wlt up to its checkpoint.
run     45s
wait    region 0 8 122 16 ~ "No PIN set"           within 10s

catcard clear  PairCommit 0000000000000000000000000000000000000000000000000000000000000000
catcard expect NotNow within 5s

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
wait    region 0 0 122 15 ~ "CatCard"              within 10s
expect  region 0 15 122 15 ~ "New"
checkpoint catcard-mk3-pin

# A device key for a commitment (any 32 bytes: the host never reveals),
# and a second PairCommit inside the five-second cooldown: Busy. The
# cooldown is counted on the core's cycle counter (`pair_tick`, from
# DWT_CYCCNT, a gap clamped to a second per poll), which does not run
# while the core sleeps, so at an idle menu it outlasts five seconds of
# time: still Busy 6 s later, over by 20 s.
catcard clear  PairCommit 1111111111111111111111111111111111111111111111111111111111111111
catcard expect Ok within 5s
catcard clear  PairCommit 2222222222222222222222222222222222222222222222222222222222222222
catcard expect Busy within 5s
run     6s
catcard clear  PairCommit 2222222222222222222222222222222222222222222222222222222222222222
catcard expect Busy within 5s

# 1. Replaced by a new PairCommit after the cooldown: abandoned.
run     14s
catcard clear  PairCommit 3333333333333333333333333333333333333333333333333333333333333333
catcard expect Ok within 5s
# 2. Ended by PairAbort before any reveal: abandoned.
catcard abort
catcard expect Ok within 5s
# 3. A reveal that does not hash to the commitment: BadRequest, abandoned.
run     20s
catcard clear  PairCommit 4444444444444444444444444444444444444444444444444444444444444444
catcard expect Ok within 5s
catcard clear  PairReveal 5555555555555555555555555555555555555555555555555555555555555555
catcard expect BadRequest within 5s

# Blocked: said on the device, refused to the host (before any cooldown is
# looked at: no wait needed).
wait    region 0 0 122 64 ~ "Pairing blocked"      within 5s
expect  region 0 0 122 64 ~ "3 pairing attempts"
png     blocked.png
catcard clear  PairCommit 6666666666666666666666666666666666666666666666666666666666666666
catcard expect Refused 70616972696e6720626c6f636b65643a2061636b6e6f776c65646765206974206f6e2074686520646576696365 within 5s
catcard log
capture LOG catcard log
host    run printf '%s' "$LOG" | grep -q "pairing blocked after abandoned handshakes"
host    run printf '%s' "$LOG" | grep -q "pairing refused"
expect  region 0 0 122 64 ~ "Pairing blocked"

# The person acknowledges it: pairing is allowed again, and an honest
# handshake pairs.
press   ok
run     1s
expect  region 0 0 122 64 !~ "Pairing blocked"
expect  region 0 0 122 15 ~ "CatCard"
# (the last device key's cooldown still runs: Busy until it is over)
run     20s
catcard pair within 5s
capture CODE catcard code
wait    region 0 14 122 18 ~ "$CODE"                within 5s
expect  region 0 31 122 16 ~ "Pair with this computer?"
press   ok
run     1s
catcard confirm within 5s
catcard send   Ping 68656c6c6f
catcard expect Ok 68656c6c6f within 5s
png     blocked-after.png
