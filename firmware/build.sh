#!/bin/sh
# Rebuild every sketch firmware/<name>/<name>.ino for the Uno and Mega 2560 into
# firmware/out/<name>_uno.hex and firmware/out/<name>_mega2560.hex
# with the Arduino IDE's arduino-cli.
# Override the CLI path with ARDUINO_CLI=..., the config dir with ARDUINO15=...
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
CLI=${ARDUINO_CLI:-"/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli"}
CONFIG_DIR=${ARDUINO15:-"$HOME/Library/Arduino15"}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$HERE/out"

build() {
  sketch=$1
  fqbn=$2
  suffix=$3
  "$CLI" compile --config-dir "$CONFIG_DIR" --fqbn "$fqbn" \
    --build-path "$TMP/$sketch-$suffix" --output-dir "$TMP/$sketch-$suffix-out" "$HERE/$sketch"
  cp "$TMP/$sketch-$suffix-out/$sketch.ino.hex" "$HERE/out/${sketch}_$suffix.hex"
  echo "wrote firmware/out/${sketch}_$suffix.hex"
}

for sketch in blink blink_classic serial_hello serial_echo millis_pwm adc_read; do
  build "$sketch" arduino:avr:uno uno
  build "$sketch" arduino:avr:mega mega2560
done
