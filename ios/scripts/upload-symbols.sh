#!/bin/sh
# 032 FR-020, R16: upload the dSYMs of an archive to Sentry so crashes read as code, not addresses.
# Only runs with SENTRY_AUTH_TOKEN set (a CI or local environment variable, never committed).
# Usage: ios/scripts/upload-symbols.sh path/to/Manbitna.xcarchive
# Env: SENTRY_AUTH_TOKEN (required), SENTRY_ORG and SENTRY_PROJECT (the iPhone app's project).
set -eu
archive=${1:?usage: upload-symbols.sh path/to/Manbitna.xcarchive}
: "${SENTRY_AUTH_TOKEN:?SENTRY_AUTH_TOKEN is not set; nothing uploaded}"
: "${SENTRY_ORG:?SENTRY_ORG is not set}"
: "${SENTRY_PROJECT:?SENTRY_PROJECT is not set}"
[ -d "$archive/dSYMs" ] || { echo "no dSYMs in $archive" >&2; exit 1; }
exec sentry-cli debug-files upload --include-sources "$archive/dSYMs"
