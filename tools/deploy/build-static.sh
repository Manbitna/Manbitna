#!/usr/bin/env bash
# Stage the web assets used by both Wrangler and the compressed-size check.
set -euo pipefail

build_root="${1:?usage: build-static.sh <build-directory>}"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
mkdir -p "$build_root/static"
cp -R "$repo_root/static/." "$build_root/static/"
if [[ ! -e "$build_root/crates" ]]; then
  ln -s "$repo_root/crates" "$build_root/crates"
fi

esbuild=(npx --yes esbuild@0.28.2)
if [[ -n "${ESBUILD_BIN:-}" ]]; then
  esbuild=("$ESBUILD_BIN")
fi
"${esbuild[@]}" \
  "$repo_root/static/js/browser-telemetry.js" \
  "$repo_root/static/js/forms.js" \
  "$repo_root/static/js/ui.js" \
  --minify --target=es2022 --outdir="$build_root/static/js" --log-level=warning
