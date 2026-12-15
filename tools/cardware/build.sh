#!/bin/sh
# Build Cardware's firmware from source, for wltemu's `cardware` model.
#
#   tools/cardware/build.sh [TAG] [OUT_DIR]
#
# Cardware publishes no firmware image, only the STM32CubeIDE project
# (github.com/cardware-wallet/cardware-hardware, MIT + Commons Clause), and
# no build script: the IDE's generated makefiles are not in the repository.
# This is that build, done with arm-none-eabi-gcc alone: every C, C++ and
# assembly file under Core/, Drivers/STM32H7xx_HAL_Driver/Src/ and
# Utilities/, with the defines and include paths the CubeMX project implies
# (USE_HAL_DRIVER, STM32H743xx), linked with the project's own
# STM32H743VITX_FLASH.ld, and `objcopy -O binary` to the raw flash image
# wltemu programs at 0x08000000 (docs/wallets/cardware.md).
#
# TAG defaults to v1.0.0, the only release; the checkout is verified
# against the commit it is known to point at. OUT_DIR defaults to fw/cardware
# in the repository (gitignored: the image is never committed, CLAUDE.md).
# The source is cloned into OUT_DIR/src-TAG and kept.
#
# Reproducible: the same compiler gives the same bytes from any checkout
# path (-ffile-prefix-map, no build id, a fixed file order). Another GCC
# release gives other bytes; docs/firmware.md lists the digest of a known
# build. Needs git, arm-none-eabi-gcc/g++ with newlib and libstdc++ for
# thumb/v7e-m+dp/hard, and sha256sum.
set -eu

TAG=${1:-v1.0.0}
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${2:-$ROOT/fw/cardware}
REPO=https://github.com/cardware-wallet/cardware-hardware.git

# The commit each known tag names (checked 2026-12-16).
case "$TAG" in
  v1.0.0) WANT=45c4c13c22daccfac6e26090ee17f18fdadf3d0b ;;
  *) WANT= ;;
esac

mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
SRC=$OUT/src-$TAG
if [ ! -d "$SRC/.git" ]; then
  git clone --quiet --depth 1 --branch "$TAG" "$REPO" "$SRC"
fi
GOT=$(git -C "$SRC" rev-parse HEAD)
if [ -n "$WANT" ] && [ "$GOT" != "$WANT" ]; then
  echo "error: $TAG is $GOT, expected $WANT" >&2
  exit 1
fi
[ -n "$WANT" ] || echo "warning: $TAG is not a known tag; building $GOT unchecked" >&2

OBJ=$OUT/obj-$TAG
rm -rf "$OBJ"
mkdir -p "$OBJ"

ARCH="-mcpu=cortex-m7 -mfpu=fpv5-d16 -mfloat-abi=hard -mthumb"
DEFS="-DUSE_HAL_DRIVER -DSTM32H743xx"
INC="-ICore/Inc -ICore/Src -IDrivers/STM32H7xx_HAL_Driver/Inc -IDrivers/STM32H7xx_HAL_Driver/Inc/Legacy -IDrivers/CMSIS/Device/ST/STM32H7xx/Include -IDrivers/CMSIS/Include -IUtilities/JPEG"
cd "$SRC"
for d in $(find Core/Inc Core/Src -type d | LC_ALL=C sort); do INC="$INC -I$d"; done
COMMON="$ARCH $DEFS $INC -Os -ffunction-sections -fdata-sections -fno-common -ffile-prefix-map=$SRC=. -w"

objs=""
for f in $(find Core Drivers/STM32H7xx_HAL_Driver/Src Utilities \( -name '*.c' -o -name '*.cpp' -o -name '*.s' \) | LC_ALL=C sort); do
  o="$OBJ/$(echo "$f" | tr / _).o"
  case "$f" in
    *.c)   arm-none-eabi-gcc $COMMON -std=gnu11 -c "$f" -o "$o" ;;
    *.cpp) arm-none-eabi-g++ $COMMON -std=gnu++17 -fno-exceptions -fno-rtti \
             -fno-threadsafe-statics -fno-use-cxa-atexit -c "$f" -o "$o" ;;
    *.s)   arm-none-eabi-gcc $ARCH -x assembler-with-cpp -c "$f" -o "$o" ;;
  esac
  objs="$objs $o"
done

ELF=$OUT/cardware-$TAG.elf
BIN=$OUT/cardware-$TAG.bin
# newlib's nosys stubs warn that they always fail; the firmware calls none.
if ! arm-none-eabi-g++ $ARCH -T STM32H743VITX_FLASH.ld --specs=nosys.specs \
  -Wl,--gc-sections -Wl,--build-id=none $objs -o "$ELF" \
  -Wl,--start-group -lc -lm -lstdc++ -lsupc++ -Wl,--end-group >"$OBJ/link.log" 2>&1; then
  cat "$OBJ/link.log" >&2
  exit 1
fi
arm-none-eabi-objcopy -O binary "$ELF" "$BIN"
rm -rf "$OBJ"
echo "$(arm-none-eabi-gcc --version | head -n 1)"
sha256sum "$BIN"
