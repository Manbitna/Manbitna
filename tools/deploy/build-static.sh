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
# Source maps let Sentry show real file, function and line in web stack traces (032 FR-044).
# Vendored *.min.js files stay as shipped: minifying htmx again makes it bigger.
scripts=()
for script in "$repo_root"/static/js/*.js; do
  [[ "$script" == *.min.js ]] || scripts+=("$script")
done
"${esbuild[@]}" \
  "${scripts[@]}" \
  --minify --sourcemap --target=es2022 --outdir="$build_root/static/js" --log-level=warning
