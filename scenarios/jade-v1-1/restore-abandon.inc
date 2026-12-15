# Jade v1.1: log in with "abandon x11 about" as a temporary signer, to the
# screen that waits for a wallet app on USB. Options -> Temporary Signer
# -> 12 Words -> Index Number, the twelve word numbers on the number pad
# (`words-abandon.inc`), no CompactSeedQR export, then USB as the
# connection. A temporary wallet needs no PIN: Jade's `auth_user` takes
# it as it is (`main/process/auth_user.c`).

include first-screen.inc

# Options is two steps right; Temporary Signer its first entry.
press   right
wait    region 0 70 150 28 ~ "Scan SeedQR"     within 5s
press   right
wait    region 0 70 150 28 ~ "Option"          within 5s
press   front
settle  500ms                                  within 5s
press   right
settle  300ms                                  within 5s
press   front
wait    screen ~ "temporarily log in with"     within 5s
press   front

# Restore Wallet: "Scan QR" is selected; 12 Words is two steps back. Then
# the entry method: Word, or Index Number (one step forward).
settle  500ms                                  within 5s
press   left
settle  300ms                                  within 5s
press   left
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
press   right
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
include words-abandon.inc

# No CompactSeedQR export ("Yes" is selected; "No" is one step back).
wait    screen ~ "as a CompactSeedQR?"         within 20s
press   left
settle  300ms                                  within 5s
press   front

# Select Connection: QR first for a temporary wallet, then USB.
wait    screen ~ "Select Connection"           within 10s
settle  300ms                                  within 5s
press   right
settle  300ms                                  within 5s
press   front
wait    screen ~ "to a compatible wallet"      within 10s
