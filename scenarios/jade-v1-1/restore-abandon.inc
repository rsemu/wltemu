# Jade v1.1: log in with "abandon x11 about" as a temporary signer, to the
# screen that waits for a wallet app on USB. Options -> Temporary Signer
# -> 12 Words -> Index Number, the twelve word numbers on the number pad
# (`words-abandon.inc`; before 1.0.42, the words on the letter keyboard:
# `letters-abandon.inc`), no CompactSeedQR export, then USB as the
# connection. A temporary wallet needs no PIN: Jade's `auth_user` takes
# it as it is (`main/process/auth_user.c`).
#
# Steps are `$PREV` and `$NEXT`: the jog switch's `left` and `right` on the
# v1.1, the wheel's `wheel-left` and `wheel-right` on the v1.0, which
# shares these includes (`scenarios/jade-v1/`).

include ../jade-v1-1/first-screen.inc

# Options is two steps right; Temporary Signer its first entry.
press   $NEXT
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   $NEXT
wait    region 0 70 150 28 ~ "Option"          within 5s
press   front
settle  500ms                                  within 5s
press   $NEXT
settle  300ms                                  within 5s
press   front
# "log in with" (1.0.37 on), "login using" before.
wait    screen ~ "temporarily log"             within 5s
press   front

# Restore Wallet: "Scan QR" is selected; 12 Words is two steps back. Then
# the entry method: Word, or Index Number (one step forward).
settle  500ms                                  within 5s
press   $PREV
settle  300ms                                  within 5s
press   $PREV
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
# 1.0.42 asks for the entry method (Word, Index Number: one step forward);
# ("nsert word": the font may not know the title's capital I)
# earlier releases go straight to the letter keyboard.
repeat  1
break if screen ~ "nsert word"
press   $NEXT
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
include ../jade-v1-1/words-abandon.inc
end
repeat  1
break if not screen ~ "nsert word"
include ../jade-v1-1/letters-abandon.inc
end

# No CompactSeedQR export ("Yes" is selected; "No" is one step back).
wait    screen ~ "as a CompactSeedQR?"         within 20s
press   $PREV
settle  300ms                                  within 5s
press   front

# Select Connection: QR first for a temporary wallet, then USB.
wait    screen ~ "Select Connection"           within 10s
settle  300ms                                  within 5s
press   $NEXT
settle  300ms                                  within 5s
press   front
wait    screen ~ "to a compatible wallet"      within 10s
