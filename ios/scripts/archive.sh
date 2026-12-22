#!/bin/sh
# Archive a tagged iPhone release for the App Store (feature 043). The version comes from the tag of
# the checked-out commit, the build number from the number of commits.
#
#   git fetch --tags && git checkout ios-v0.2.0
#   ios/scripts/archive.sh <TEAM_ID> [xcodebuild args...]
#
# Env: MANBITNA_SENTRY_DSN (crash reports, 032), DD and others as in xcb.sh.
set -eu
cd "$(dirname "$0")/../.."
team=${1:?usage: ios/scripts/archive.sh <TEAM_ID> [xcodebuild args...]}; shift
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "uncommitted changes: archive a clean checkout of the tag" >&2; exit 1; }
[ "$(git rev-parse --is-shallow-repository)" = false ] || { echo "shallow clone: the build number needs the full history (git fetch --unshallow)" >&2; exit 1; }
tag=$(git tag --points-at HEAD --list 'ios-v*' --sort=-version:refname | head -n 1)
[ -n "$tag" ] || { echo "this commit has no ios-v* tag: run the iPhone release workflow, then check out its tag" >&2; exit 1; }
version=${tag#ios-v}
build=$(git rev-list --count HEAD)
archive=$PWD/ios/build/Manbitna-$version-$build.xcarchive
[ -n "${MANBITNA_SENTRY_DSN:-}" ] || echo "MANBITNA_SENTRY_DSN is not set: this build sends no crash reports" >&2

DEST='generic/platform=iOS' ios/scripts/xcb.sh archive -configuration Release -archivePath "$archive" \
  -allowProvisioningUpdates "DEVELOPMENT_TEAM=$team" "MARKETING_VERSION=$version" \
  "CURRENT_PROJECT_VERSION=$build" "MANBITNA_SENTRY_DSN=${MANBITNA_SENTRY_DSN:-}" "$@"
echo "$archive"
echo "Next: open it (Xcode Organizer), Distribute App, App Store Connect."
