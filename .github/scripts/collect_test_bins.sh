#!/usr/bin/env bash
# Compiles the test binaries of the given cargo packages once and copies them to a directory, so the
# jobs that run them do not compile anything. Usage: collect_test_bins.sh <out-dir> <cargo test args>
set -euo pipefail
out=$1
shift
mkdir -p "$out"
cargo test --no-run --message-format=json "$@" \
  | jq -r 'select(.reason == "compiler-artifact" and .profile.test == true and .executable != null) | "\(.target.name) \(.executable)"' \
  | while read -r name exe; do
      cp "$exe" "$out/$name"
    done
ls -l "$out"
