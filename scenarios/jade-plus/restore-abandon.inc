# Jade Plus and Core: log in with "abandon x11 about" as a temporary
# signer, as `scenarios/jade-v1-1/restore-abandon.inc` does on the v1.1
# (whose notes apply), by word number on the number pad
# (`words-abandon.inc`, the Plus's geometry), or before 1.0.42 on the
# letter keyboard (`letters-abandon.inc`). `$OPTIONS`: how many steps
# right the carousel's Options tile is; `$TO12`: how many steps back from
# where the restore menu starts "12 Words" is (Scan QR, selected, two
# after it on the Plus; on the Core, with no Scan QR, 12 Words itself).

include ../jade-plus/first-screen.inc

# Options is `$OPTIONS` steps right (the Plus has Scan SeedQR before it,
# the Core no camera); Temporary Signer its first entry.
repeat  $OPTIONS
press   right
settle  300ms                                  within 5s
end
wait    region 0 90 190 40 ~ "Options"         within 5s
press   front
settle  500ms                                  within 5s
press   right
settle  300ms                                  within 5s
press   front
# "log in with" (1.0.37 on), "login using" before.
wait    screen ~ "temporarily log"             within 5s
press   front

# Restore Wallet: "Scan QR" is selected; 12 Words is two steps back. Then
# the entry method: Word, or Index Number (one step forward).
settle  500ms                                  within 5s
repeat  $TO12
press   left
settle  300ms                                  within 5s
end
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
# 1.0.42 asks for the entry method (Word, Index Number: one step forward);
# ("nsert word": the font may not know the title's capital I)
# earlier releases go straight to the letter keyboard.
repeat  1
break if screen ~ "nsert word"
press   right
settle  300ms                                  within 5s
press   front
settle  500ms                                  within 5s
include ../jade-plus/words-abandon.inc
end
repeat  1
break if not screen ~ "nsert word"
include ../jade-plus/letters-abandon.inc
end

# No CompactSeedQR export ("Yes" is selected; "No" is one step back). The
# Core, with no camera, does not ask.
repeat  100
break if screen ~ "CompactSeedQR"
break if screen ~ "Select Connection"
break if screen ~ "compatible wallet"
run     200ms
end
repeat  1
break if not screen ~ "CompactSeedQR"
press   left
settle  300ms                                  within 5s
press   front
end

# Select Connection: QR first for a temporary wallet, then USB. The Core,
# with no camera, goes straight to USB.
repeat  50
break if screen ~ "Select Connection"
break if screen ~ "compatible wallet"
run     200ms
end
repeat  1
break if not screen ~ "Select Connection"
settle  300ms                                  within 5s
press   right
settle  300ms                                  within 5s
press   front
end
wait    screen ~ "to a compatible wallet"      within 10s
