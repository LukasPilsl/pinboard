#!/usr/bin/env bash
# CI test runner: `cargo test --workspace`, with one retry for three known timing flakes.
#
# Three real-time tests depend on wall-clock timing and can fail on loaded runners:
#   millis_pwm_reports_duty_and_dims_led   (desktop/src-tauri/src/template_cmds.rs)
#   max_speed_toggles_d13                  (engine/src/emulator.rs)
#   fake_cli_cancel_within_one_second      (engine/src/toolchain/tests.rs)
# If (and only if) every failed test is one of these, they are re-run once, alone. Any other
# failure, or a failure of the re-run, fails the job.
set -uo pipefail

KNOWN=(millis_pwm_reports_duty_and_dims_led max_speed_toggles_d13 fake_cli_cancel_within_one_second)
LOG=$(mktemp)

cargo test --workspace --no-fail-fast 2>&1 | tee "$LOG"
status=${PIPESTATUS[0]}
[ "$status" -eq 0 ] && exit 0

failed=()
while IFS= read -r line; do failed+=("$line"); done < <(sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$LOG" | sed 's/.*:://' | sort -u)
if [ "${#failed[@]}" -eq 0 ]; then
  echo "cargo test failed without a failed test (build or harness error): not retrying" >&2
  exit "$status"
fi

retry=()
for t in "${failed[@]}"; do
  ok=0
  for k in "${KNOWN[@]}"; do [ "$t" = "$k" ] && ok=1; done
  if [ "$ok" -eq 0 ]; then
    echo "::error::test '$t' failed and is not a known flake: not retrying" >&2
    exit "$status"
  fi
  retry+=("$t")
done

echo "::warning::retrying known flaky tests once: ${retry[*]}"
# Test names are module-qualified: match by substring and require success.
for t in "${retry[@]}"; do
  cargo test --workspace -- "$t" || exit 1
done
