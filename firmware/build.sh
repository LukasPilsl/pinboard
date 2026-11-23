#!/bin/sh
# Rebuild firmware/out/blink_uno.hex and firmware/out/blink_mega2560.hex
# from firmware/blink/blink.ino with the Arduino IDE's arduino-cli.
# Override the CLI path with ARDUINO_CLI=..., the config dir with ARDUINO15=...
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
CLI=${ARDUINO_CLI:-"/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli"}
CONFIG_DIR=${ARDUINO15:-"$HOME/Library/Arduino15"}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$HERE/out"

build() {
  fqbn=$1
  name=$2
  "$CLI" compile --config-dir "$CONFIG_DIR" --fqbn "$fqbn" \
    --build-path "$TMP/$name" --output-dir "$TMP/$name-out" "$HERE/blink"
  cp "$TMP/$name-out/blink.ino.hex" "$HERE/out/$name.hex"
  echo "wrote firmware/out/$name.hex"
}

build arduino:avr:uno blink_uno
build arduino:avr:mega blink_mega2560
