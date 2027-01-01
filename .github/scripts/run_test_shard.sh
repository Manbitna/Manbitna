#!/usr/bin/env bash
# Runs shard K of N of a prebuilt libtest binary, from the package directory cargo would use.
# Usage: run_test_shard.sh <binary> <package-dir> <shard K> <shards N>
# Tests are split by their sorted position, so every test runs in exactly one shard. The binary
# was built at the same checkout path, so paths baked in with env!/include_str! still resolve.
set -euo pipefail
bin=$(realpath "$1")
dir=$2
k=$3
n=$4
cd "$dir"
names=$("$bin" --list --format terse | sed -n 's/: test$//p' | sort | awk -v k="$k" -v n="$n" '(NR - 1) % n == k - 1')
if [ -z "$names" ]; then
  echo "shard $k/$n has no tests"
  exit 0
fi
echo "shard $k/$n: $(echo "$names" | wc -l | tr -d ' ') tests"
# shellcheck disable=SC2086
exec "$bin" --exact $names
