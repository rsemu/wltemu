# Coldcard Mk2 (the Mk3 board on an STM32L475 with an ATECC508A), on a
# release from the archive: the bootloader that release carries is the
# Mk3's, and it stops on the Mk2's secure element. It reads SE1's
# configuration zone (four 32-byte blocks: the 508A's RevNum 00 00 50 00
# where a 608A has 00 00 60 02, and no AES_Enable), draws `#fwf`, its fatal
# assertion screen (coldcard-emu BOOT-SEQUENCE.md §3), and never writes
# SE1. The same boot on the same MCU with an ATECC608A provisions and runs
# the firmware, and the Mk3 board with a 508A stops the same way, so it is
# the part, not the MCU (docs/wallets/coldcard.md, "Mk2"). A real Mk2 runs
# its own bootloader, the 508A build, which no image in the archive has;
# with one (`bootloader PATH`) the board runs it instead.
#
#   wltemu script scenarios/coldcard-mk2-boot.wlt
#   wltemu matrix --scenario scenarios/coldcard-mk2-boot.wlt --versions all --jobs 2
#
# The image is fetched from Coinkite's signed list and cached (`wltemu fw`).

model   coldcard-mk2
image   fw:4.2.0

# `#fwf`, the exact frame: FNV-1a over the 128x64 RGBA screen (`show`
# prints it). Drawn within a second of reset; it stays.
wait    screen == 19caf78287ec166c    within 5s
run     5s
expect  screen == 19caf78287ec166c

# It seeded its RNG on the way (rsemu#73 meters), and never got as far as
# asking SE1 for anything but its configuration.
expect  entropy STM32L475RG delivered >= 32

show
