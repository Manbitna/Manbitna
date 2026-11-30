#!/usr/bin/env bash
# Does Cloudflare R2 accept the S3 conditional writes that OpenTofu's `use_lockfile` needs?
#
# The lock file is created with `If-None-Match: *`: the second of two concurrent creates must fail with
# 412 PreconditionFailed. Run this once after the bootstrap apply (T002) and record the outcome in
# specs/001-school-workspace-access/research.md R15. If it passes, uncomment `use_lockfile = true` in
# infra/envs/*/versions.tf.
#
# Needs the AWS CLI v2 and these variables (the bootstrap outputs):
#   CLOUDFLARE_ACCOUNT_ID, AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY
# Optional: STATE_BUCKET (default manbitna-tofu-state).
set -euo pipefail

: "${CLOUDFLARE_ACCOUNT_ID:?set CLOUDFLARE_ACCOUNT_ID}"
: "${AWS_ACCESS_KEY_ID:?set AWS_ACCESS_KEY_ID}"
: "${AWS_SECRET_ACCESS_KEY:?set AWS_SECRET_ACCESS_KEY}"
bucket="${STATE_BUCKET:-manbitna-tofu-state}"
endpoint="https://${CLOUDFLARE_ACCOUNT_ID}.r2.cloudflarestorage.com"
key="locktest/$(date +%s)-$$.lock"
body="$(mktemp)"
trap 'rm -f "$body"; aws s3api delete-object --endpoint-url "$endpoint" --region auto --bucket "$bucket" --key "$key" >/dev/null 2>&1 || true' EXIT
echo "lock test" >"$body"

put() {
  aws s3api put-object --endpoint-url "$endpoint" --region auto \
    --bucket "$bucket" --key "$key" --body "$body" "$@" 2>&1
}

echo "1. First conditional create (If-None-Match: *) must succeed"
if ! put --if-none-match '*' >/dev/null; then
  echo "FAIL: R2 rejected a conditional create. Keep use_lockfile off." >&2
  exit 1
fi

echo "2. Second conditional create on the same key must fail with 412"
if out="$(put --if-none-match '*')"; then
  echo "FAIL: R2 accepted the second create, so conditional writes are not enforced. Keep use_lockfile off." >&2
  exit 1
fi
if grep -q "PreconditionFailed" <<<"$out"; then
  echo "PASS: R2 enforces If-None-Match. use_lockfile = true is safe to enable."
else
  echo "INCONCLUSIVE: the second create failed, but not with PreconditionFailed:" >&2
  echo "$out" >&2
  exit 2
fi
