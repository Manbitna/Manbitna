#!/usr/bin/env bash
# 037 FR-014: recover the staging project left tainted when Compute API activation failed.
# This changes only the OpenTofu state marker; it does not create, delete or alter the project.
set -euo pipefail
address='module.firebase[0].google_project.staging'
expected='projects/manbitna-notify-stage-7847'
state=$(tofu state show -no-color "$address")
if ! printf '%s\n' "$state" | grep -Eq "^[[:space:]]*id[[:space:]]*=[[:space:]]*\"${expected}\""; then
  printf '%s\n' 'Refusing recovery: staging state does not identify the expected Firebase project.' >&2
  exit 1
fi
tofu untaint -lock-timeout=10m "$address"
