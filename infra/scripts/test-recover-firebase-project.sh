#!/usr/bin/env bash
# 037 FR-014: verify exact state target before removing a taint.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/firebase-recovery-test.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
cat > "$work/tofu" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$1 $2" == "state show" ]]; then
  printf '  id = "%s"\n' "$MOCK_PROJECT"
elif [[ "$1" == untaint ]]; then
  printf '%s\n' "$*" > "$MOCK_ACTION"
else
  exit 1
fi
MOCK
chmod +x "$work/tofu"
export PATH="$work:$PATH" MOCK_ACTION="$work/action"
export MOCK_PROJECT=projects/manbitna-notify-stage-7847
"$root/infra/scripts/recover-firebase-project.sh"
grep -Fxq 'untaint -lock-timeout=10m module.firebase[0].google_project.staging' "$MOCK_ACTION"
rm "$MOCK_ACTION"
export MOCK_PROJECT=projects/unrelated-project
if "$root/infra/scripts/recover-firebase-project.sh" 2>/dev/null; then
  echo 'Recovery must reject an unrelated project' >&2
  exit 1
fi
[[ ! -e "$MOCK_ACTION" ]]
printf 'Firebase state recovery tests passed\n'
