#!/usr/bin/env bash
# Offline bootstrap tests: all credentials and destinations are fictional.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/firebase-bootstrap-test.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/runner"
cat > "$work/bin/gh" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$1 $2" == "secret list" ]]; then
  cat "$MOCK_SECRETS"
elif [[ "$1 $2" == "secret set" ]]; then
  name="$5"
  cat > "$MOCK_OUTPUT/$name"
  [[ "${MOCK_FAIL_SECRET:-}" != "$name" ]] || exit 1
  printf '%s\n' "$name" >> "$MOCK_SECRETS"
else
  exit 1
fi
MOCK
cat > "$work/bin/gcloud" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
case "$4" in
  create)
    file="$5"; account=""
    for arg in "$@"; do case "$arg" in --iam-account=*) account="${arg#*=}";; esac; done
    jq -n --arg email "$account" '{client_email:$email,private_key_id:"fictional-id",private_key:"fictional-key"}' > "$file"
    printf 'create\n' >> "$MOCK_ACTIONS"
    ;;
  delete) printf 'delete\n' >> "$MOCK_ACTIONS" ;;
  *) exit 1 ;;
esac
MOCK
chmod +x "$work/bin/gh" "$work/bin/gcloud"
export PATH="$work/bin:$PATH" RUNNER_TEMP="$work/runner" MOCK_OUTPUT="$work"
export MOCK_SECRETS="$work/secrets" MOCK_ACTIONS="$work/actions"
export DEPLOY_ENVIRONMENT=fictional GH_TOKEN=fictional FIREBASE_PROJECT_ID=fictional-project
export FIREBASE_CI_EMAIL=ci@example.invalid FIREBASE_SENDER_EMAIL=sender@example.invalid
export GOOGLE_BOOTSTRAP_ACCESS_TOKEN=fictional
: > "$MOCK_SECRETS"; : > "$MOCK_ACTIONS"
"$root/infra/scripts/bootstrap-firebase-keys.sh"
[[ $(grep -c '^create$' "$MOCK_ACTIONS") == 2 ]]
grep -Fxq GOOGLE_CI_CREDENTIALS "$MOCK_SECRETS"
grep -Fxq INBOX_FCM_PRIVATE_KEY "$MOCK_SECRETS"
[[ $(cat "$work/INBOX_FCM_PRIVATE_KEY") == fictional-key ]]
# A retry does not create new keys and does not require the bootstrap token.
unset GOOGLE_BOOTSTRAP_ACCESS_TOKEN
"$root/infra/scripts/bootstrap-firebase-keys.sh"
[[ $(grep -c '^create$' "$MOCK_ACTIONS") == 2 ]]
# A failed GitHub secret write revokes the newly created orphan key.
printf 'GOOGLE_CI_CREDENTIALS\n' > "$MOCK_SECRETS"
export GOOGLE_BOOTSTRAP_ACCESS_TOKEN=fictional MOCK_FAIL_SECRET=INBOX_FCM_PRIVATE_KEY
if "$root/infra/scripts/bootstrap-firebase-keys.sh"; then
  echo 'Expected a failed secret write' >&2
  exit 1
fi
grep -Fxq delete "$MOCK_ACTIONS"
printf 'Firebase bootstrap tests passed\n'
