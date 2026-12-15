# SeedSigner on the Raspberry Pi Zero: the release's SD-card image boots to
# the home menu, and the joystick moves its selection.
#
# rsemu's `seedsigner` board (BCM2835, the Waveshare 1.3" HAT) with the
# SeedSigner OS image in its socket: rsemu's boot hand-off stands in for
# the VideoCore's firmware (config.txt, the kernel, the device tree), and
# everything from the kernel's first instruction on is the release's own.
#
#   wltemu script scenarios/seedsigner/first-screen.wlt
#
# About 22 s of virtual time to Home; 3 to 4 host minutes on a release build.

model   seedsigner
image   fw:0.8.8
font    seedsigner.glyphs

include boot.inc
png     seedsigner-home.png
# The four entries, Scan selected (black on orange; the others white on
# grey).
expect  region 30 104 62 22 ~ "Scan"
expect  region 140 104 75 22 ~ "Seeds"
expect  region 30 195 80 28 ~ "Tools"
expect  region 135 195 88 28 ~ "Settings"

# Right: Seeds is selected, Scan is not.
mark    screen
press   right
wait    screen changed                    within 5s
settle  500ms                             within 10s
png     seedsigner-home-seeds.png
expect  region 140 104 75 22 ~ "Seeds"
