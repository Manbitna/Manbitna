#!/usr/bin/env bash
# 037: one-time CI bootstrap. Private keys never enter Terraform state or logs.
set -euo pipefail
umask 077
: "${DEPLOY_ENVIRONMENT:?The GitHub environment is required}"
: "${GH_TOKEN:?The repository administration token is required}"
: "${FIREBASE_PROJECT_ID:?The Firebase project ID is required}"
: "${FIREBASE_CI_EMAIL:?The CI service account is required}"
: "${FIREBASE_SENDER_EMAIL:?The sender service account is required}"
: "${RUNNER_TEMP:?A private runner temporary directory is required}"

work=$(mktemp -d "${RUNNER_TEMP%/}/firebase-bootstrap.XXXXXXXX")
pending_account=""
pending_key=""
cleanup() {
  if [[ -n "$pending_account" && -n "$pending_key" ]]; then
    CLOUDSDK_AUTH_ACCESS_TOKEN="$GOOGLE_BOOTSTRAP_ACCESS_TOKEN" gcloud iam service-accounts keys delete "$pending_key" \
      --iam-account="$pending_account" --project="$FIREBASE_PROJECT_ID" --quiet >/dev/null 2>&1 || \
      printf '%s\n' 'Warning: an uninstalled Google service-account key may need revocation.' >&2
  fi
  rm -rf "$work"
}
trap cleanup EXIT

secret_names=$(gh secret list --env "$DEPLOY_ENVIRONMENT" --json name --jq '.[].name')
has_secret() { printf '%s\n' "$secret_names" | grep -Fxq "$1"; }
if has_secret GOOGLE_CI_CREDENTIALS && has_secret INBOX_FCM_PRIVATE_KEY; then
  exit 0
fi
: "${GOOGLE_BOOTSTRAP_ACCESS_TOKEN:?Missing short-lived bootstrap token for Firebase credential creation}"

create_key() {
  local account="$1" file="$2"
  CLOUDSDK_AUTH_ACCESS_TOKEN="$GOOGLE_BOOTSTRAP_ACCESS_TOKEN" gcloud iam service-accounts keys create "$file" \
    --iam-account="$account" --project="$FIREBASE_PROJECT_ID" --quiet >/dev/null
  pending_account="$account"
  pending_key=$(jq -er '.private_key_id' "$file")
  jq -e --arg email "$account" '.client_email == $email and (.private_key | type == "string" and length > 0)' "$file" >/dev/null
}

if ! has_secret GOOGLE_CI_CREDENTIALS; then
  create_key "$FIREBASE_CI_EMAIL" "$work/ci.json"
  gh secret set --env "$DEPLOY_ENVIRONMENT" GOOGLE_CI_CREDENTIALS < "$work/ci.json"
  pending_account=""; pending_key=""
fi

if ! has_secret INBOX_FCM_PRIVATE_KEY; then
  create_key "$FIREBASE_SENDER_EMAIL" "$work/sender.json"
  jq -er '.private_key' "$work/sender.json" | gh secret set --env "$DEPLOY_ENVIRONMENT" INBOX_FCM_PRIVATE_KEY
  pending_account=""; pending_key=""
fi
