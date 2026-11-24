#!/usr/bin/env bash
# End-to-end check that the Arduino IDE's own arduino-cli lists the Pinboard virtual port
# after "Install Arduino IDE connection". Everything runs in a temp dir: scratch sketchbook,
# scratch arduino-cli data dir, scratch ports dir. Your real sketchbook and Arduino15 are
# never touched.
#
#   ARDUINO_CLI=<path to arduino-cli>   default: the Arduino IDE 2.x bundle on macOS
#   scripts/ide-visibility-check.sh
set -euo pipefail
cd "$(dirname "$0")/.."
DEFAULT="/Applications/Arduino IDE.app/Contents/Resources/app/lib/backend/resources/arduino-cli"
export PINBOARD_ARDUINO_CLI="${ARDUINO_CLI:-$DEFAULT}"
[ -x "$PINBOARD_ARDUINO_CLI" ] || { echo "arduino-cli not found; set ARDUINO_CLI=<path>" >&2; exit 2; }
"$PINBOARD_ARDUINO_CLI" version
cargo test -p pinboard-desktop arduino_cli_lists_the_virtual_port_after_install -- --ignored --nocapture
