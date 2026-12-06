#!/bin/sh
# xcodebuild with a clean environment (feature 017): a shell's CC/CXX/LDFLAGS (e.g. Homebrew LLVM)
# would replace Apple's clang, and `safe.bareRepository=explicit` in a global git config breaks
# SwiftPM's repository cache. Usage: ios/scripts/xcb.sh build|test [xcodebuild args...]
# Env: SCHEME (Manbitna), DD (derived data dir, default /tmp/mb-dd-$USER), DEST (simulator).
set -eu
cd "$(dirname "$0")/.."
action=$1; shift
exec env -u CC -u CXX -u LDFLAGS -u CFLAGS -u CPPFLAGS \
  GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.bareRepository GIT_CONFIG_VALUE_0=all \
  xcodebuild "$action" -project Manbitna.xcodeproj -scheme "${SCHEME:-Manbitna}" \
  -destination "${DEST:-platform=iOS Simulator,name=iPhone 17}" \
  -derivedDataPath "${DD:-/tmp/mb-dd-${USER:-ci}}" \
  -skipPackagePluginValidation -skipMacroValidation "$@"
