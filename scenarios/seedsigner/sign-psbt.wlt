# SeedSigner on the Raspberry Pi Zero: sign a PSBT through the camera,
# airgapped. The unsigned PSBT goes in as animated UR (`crypto-psbt`) in
# front of the lens, the device shows what it spends, pays and keeps, and
# the signed PSBT comes back as animated UR on its screen, read off the
# frames.
#
# The PSBT is scenarios/coldcard-mk3/unsigned.psbt in Base64 (Krux's
# `sign-start.inc` $PSBT; `wltemu::drive::btc::psbt::unsigned` makes it): it
# spends 100 000 sat from the first BIP-84 address of "abandon x11 about",
# pays 60 000 to bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 and 39 000 back
# to the wallet's first change address, 1 000 fee. Cut into UR parts of 60
# bytes (seven), as a phone wallet animates them.
#
# Checks: the amounts and the addresses on the review screens (Review
# Transaction, Transaction Math, Will Send, Your Change: SeedSigner itself
# verifies the change address against the seed); the signed PSBT, read off
# the screen (`capture SIGNED qr parts`), finalizes to a transaction whose
# input verifies against the output it spends, and that pays what it
# should.
#
#   wltemu script scenarios/seedsigner/sign-psbt.wlt [--prefix-state DIR]

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include load-abandon.inc

env PSBT cHNidP8BAHECAAAAAT7lkRHJCb3ITrYM+ARjkBicJf2ZlFvwAz9ESeRQRPcvAAAAAAD9////AmDqAAAAAAAAFgAUdR526BmRltRUlBxF0bOjI/FDO9ZYmAAAAAAAABYAFD40mF3Kb93J+zaZQOTH2OKHP1KcAAAAAAABAFICAAAAAaZW4WZ0x8FycXbF2oglvbjJbtrnggK01BhuSrgqCyGhAAAAAAD/////AaCGAQAAAAAAFgAUwM681sPTyox13F7GLr5VMw75EOIAAAAAAQEfoIYBAAAAAAAWABTAzrzWw9PKjHXcXsYuvlUzDvkQ4iIGAzDVT9DdQgpuX402JPXzSCyuNQ951fB1O/W+75wtka88GHPF2gpUAACAAAAAgAAAAIAAAAAAAAAAAAAAIgIDAlMkiI5Cmrjj268feAJki5zQHptBhIXF+kwbm1cA4aYYc8XaClQAAIAAAACAAAAAgAEAAAAAAAAAAA==
qrparts PARTS ur 60 $PSBT

# Scan transaction (selected on the seed's options): the scanner. The parts
# in turn, 700 ms each, until SeedSigner has them all and shows the review.
press   press
wait    screen changed                    within 10s
run     1s
repeat  6
repeat  $PARTS_COUNT
nth     PART "$PARTS" $N
camera  qr $PART
run     700ms
end
break if region 58 10 150 28 ~ "eview"
end
camera  none
wait    region 58 10 150 28 ~ "eview"   within 60s
run     1s
checkpoint seedsigner-psbt-review

# The overview animates its flow lines: no settling here, nor on the
# screens after it. The animation keeps SeedSigner drawing, and on 0.6.0
# a press can come while it does and not be read: each screen's press is
# made again if the screen has not gone 10 s later. Each is waited for
# by its title, by the part every release shares: 0.8.8's "Review Transaction", "Transaction Math" and
# "Sign Transaction" are "Review PSBT", "PSBT Math" and "Sign PSBT" on
# 0.8.5 and earlier (and the title's first letter sits under the back
# button on 0.8.8).
png     seedsigner-psbt-review.png
expect  region 75 58 150 28 ~ "60,000 sats"
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 58 10 150 28 !~ "eview"
  end
  break if region 58 10 150 28 !~ "eview"
end
wait    region 50 10 185 28 ~ "Math"   within 30s
run     500ms
png     seedsigner-psbt-math.png
# The input and the recipient. The fee row is not read: on some releases
# it sits against the rule under it, which no region separates from it.
expect  region 8 57 200 25 ~ "100,000input"
expect  region 8 84 200 24 ~ "-60,000recipient"
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Math"
  end
  break if region 50 10 185 28 !~ "Math"
end
wait    region 50 10 185 28 ~ "Will Send"  within 30s
run     500ms
png     seedsigner-psbt-send.png
expect  screen ~ "60,000 sats"
expect  screen ~ "bc1qw508d6qejx"
expect  screen ~ "tdg4y5r3zarvary"
expect  screen ~ "0c5xw7kv8f3t4"
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Will Send"
  end
  break if region 50 10 185 28 !~ "Will Send"
end
wait    region 50 10 185 28 ~ "Your Change" within 30s
run     500ms
png     seedsigner-psbt-change.png
expect  screen ~ "39,000 sats"
# 0.6.0 scrolls the change's details (its derivation, then "Address
# verified!") over the address: wait for the line.
expect  screen ~ "Address verified!"     within 15s
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Your Change"
  end
  break if region 50 10 185 28 !~ "Your Change"
end
wait    region 50 10 185 28 ~ "Sign"   within 30s
# 0.6.0 draws the title before the button: wait for "Approve" ("Approve
# PSBT" before 0.8.5).
wait    region 14 203 212 27 ~ "Approve" within 30s
run     500ms
repeat  3
  press press
  repeat 100
    run 100ms
    break if region 50 10 185 28 !~ "Sign"
  end
  break if region 50 10 185 28 !~ "Sign"
end

# The signed PSBT, as many UR parts as SeedSigner animates.
capture SIGNED qr parts                   within 120s
btc     psbt "$SIGNED" spends bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu 100000 pays bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 60000 bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el 39000
png     seedsigner-psbt-signed.png
