#!/usr/bin/env bash
# Rebuild the firmware fixtures in firmware/out/ from firmware/<sketch>/<sketch>.ino with arduino-cli and
# a PINNED core (arduino:avr@1.8.6). Prints the sha256 of every produced hex file (also written to
# firmware/out/SHA256SUMS). See firmware/README.md.
#
# arduino-cli must be on PATH (or set ARDUINO_CLI). It runs in a private sandbox: its data and
# sketchbook dirs live in a temp dir, so ~/.arduino15, ~/Library/Arduino15 and ~/Documents/Arduino
# are never read or written. Set SANDBOX=/some/dir to keep the downloaded core between runs.
set -euo pipefail

CORE_VERSION=1.8.6
CLI=${ARDUINO_CLI:-arduino-cli}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SANDBOX=${SANDBOX:-$(mktemp -d)}
OUT=${OUT:-$ROOT/firmware/out}
mkdir -p "$SANDBOX" "$OUT"

export ARDUINO_DIRECTORIES_DATA="$SANDBOX/data"
export ARDUINO_DIRECTORIES_USER="$SANDBOX/user"
export ARDUINO_DIRECTORIES_DOWNLOADS="$SANDBOX/downloads"
unset ARDUINO_BOARD_MANAGER_ADDITIONAL_URLS
export ARDUINO_UPDATER_ENABLE_NOTIFICATION=false
mkdir -p "$ARDUINO_DIRECTORIES_DATA" "$ARDUINO_DIRECTORIES_USER" "$ARDUINO_DIRECTORIES_DOWNLOADS"

"$CLI" version
"$CLI" core update-index
"$CLI" core install "arduino:avr@$CORE_VERSION"

SKETCHES=(blink blink_classic serial_hello serial_echo millis_pwm adc_read)
for sketch in "${SKETCHES[@]}"; do
  for entry in uno:arduino:avr:uno mega2560:arduino:avr:mega; do
    suffix=${entry%%:*}
    fqbn=${entry#*:}
    build="$SANDBOX/build/$sketch-$suffix"
    mkdir -p "$build"
    "$CLI" compile --fqbn "$fqbn" --build-path "$build" --output-dir "$build/out" "$ROOT/firmware/$sketch"
    cp "$build/out/$sketch.ino.hex" "$OUT/${sketch}_$suffix.hex"
  done
done

if command -v sha256sum >/dev/null; then SUM=(sha256sum); else SUM=(shasum -a 256); fi
(cd "$OUT" && "${SUM[@]}" ./*.hex | sed 's# \./# #' | tee SHA256SUMS)
