#!/usr/bin/env bash
# End-to-end checks with the Arduino IDE's own arduino-cli. Everything runs in temp dirs:
# scratch sketchbook, scratch arduino-cli data dir (a COPY of the arduino:avr core), scratch
# ports dir. Your real sketchbook and Arduino15 are never written (Arduino15 is only read).
#  1. after "Install Arduino IDE connection" `board list` shows the port (protocol pinboard).
#  2. `arduino-cli upload --protocol pinboard` flashes the echo sketch, then
#     `arduino-cli monitor --protocol pinboard` echoes what is sent (Uno and Mega).
#
#   ARDUINO_CLI=<path to arduino-cli>        default: the Arduino IDE 2.x bundle on macOS
#   PINBOARD_ARDUINO_PACKAGES=<.../packages/arduino>   default: ~/Library/Arduino15/packages/arduino
#   scripts/ide-visibility-check.sh
set -euo pipefail
cd "$(dirname "$0")/.."
DEFAULT="/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli"
export PINBOARD_ARDUINO_CLI="${ARDUINO_CLI:-$DEFAULT}"
[ -x "$PINBOARD_ARDUINO_CLI" ] || { echo "arduino-cli not found; set ARDUINO_CLI=<path>" >&2; exit 2; }
"$PINBOARD_ARDUINO_CLI" version
cargo test -p pinboard-desktop arduino_cli_lists_the_virtual_port_after_install -- --ignored --nocapture
# Upload with an explicit FQBN works with the opt-in off (default) and on.
PINBOARD_IDENTIFY=0 cargo test -p pinboard-desktop arduino_cli_uploads_and_monitor_echoes -- --ignored --nocapture
PINBOARD_IDENTIFY=1 cargo test -p pinboard-desktop arduino_cli_uploads_and_monitor_echoes -- --ignored --nocapture
