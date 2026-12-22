# Feature Specification: Versioned releases of the phone apps

**Feature Branch**: `043-mobile-semver-releases`

**Created**: 2026-12-22

**Status**: Built, first release pending

**Input**: "Setup semver release process for mobile apps." Decided with the founder on 2026-12-22: each app has its own version, the founder picks the bump by hand, and the jobs build but do not upload to a store.

**Depends on**: [017](../017-ios-app/spec.md) (iPhone app), [032](../032-observability/spec.md) (crash reports grouped by release), [034](../034-play-store-release/spec.md) (signed Android bundle; this feature replaces the version name typed by hand).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The founder releases a new Android version (Priority: P1)

The founder starts the Android release and chooses major, minor or patch. They get a signed bundle with the next version, and the repository records which commit it came from and what changed.

**Why this priority**: today the version is typed by hand and nothing links a bundle to its commit.

**Independent Test**: start a patch release and compare the version in the bundle name, the tag and the release page.

**Acceptance Scenarios**:

1. **Given** the last Android release is 0.2.3, **When** the founder releases a patch, a minor or a major, **Then** the version is 0.2.4, 0.3.0 or 1.0.0.
2. **Given** the build fails, **When** the job stops, **Then** no tag and no release exist, and the next attempt uses the same version.
3. **Given** a finished release, **When** the founder opens its page, **Then** it shows the version, the build number and the Android changes since the previous Android release.

### User Story 2 - The founder releases a new iPhone version (Priority: P2)

The founder starts the iPhone release, chooses the bump, then archives the tagged commit on their Mac with one command. The archive carries the version of the tag.

**Why this priority**: the iPhone app is not on the App Store yet, and the founder signs it on their Mac.

**Independent Test**: check out an iPhone tag, run the archive command and read the version inside the archive.

**Acceptance Scenarios**:

1. **Given** Android is at 0.4.0 and iPhone at 0.1.2, **When** the founder releases an iPhone minor, **Then** the iPhone version is 0.2.0 and Android stays at 0.4.0.
2. **Given** a commit without an iPhone tag, or uncommitted changes, **When** the founder runs the archive command, **Then** it stops and says why.

### Edge Cases

- An app has no tag yet: its version is counted from 0.1.0, the version both apps carry today.
- Two releases of one app start together: the second waits, then takes the following version.
- A release is started from another branch than `main`: it stops before building.
- The store rejects a build: the founder releases a new patch. A tag is never moved or reused.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each app MUST have its own version `MAJOR.MINOR.PATCH`, computed from that app's highest release tag and the chosen bump. Nobody types a version.
- **FR-002**: Bumps mean: **major**, people must relearn or lose something they use; **minor**, a new function or screen; **patch**, fixes and wording only.
- **FR-003**: A release MUST start by hand and only from `main`.
- **FR-004**: A release MUST create a tag (`android-vX.Y.Z` or `ios-vX.Y.Z`) and a release page on the built commit, and for Android only after the signed bundle exists.
- **FR-005**: The release page MUST list the commits that touched that app or the shared translations since its previous release.
- **FR-006**: The store build number MUST increase with every release of an app. The Android sequence of 034 FR-003 MUST continue without a reset.
- **FR-007**: The iPhone archive command MUST take its version from the tag of the checked-out commit, and stop when there is no tag or when tracked files have changed.
- **FR-008**: No release job uploads to a store (034 FR-005 stays).

### Key Entities

- **Release tag**: app and version on one commit; the only record of the current version.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Any store build can be traced to its commit from its version alone.
- **SC-002**: Starting a release takes one choice (the bump) and no file edit or pull request.
- **SC-003**: No two releases of one app share a version or a build number.

## Assumptions

- The version is independent of the server's; the API contract, not the app version, governs compatibility.
- Out of scope: upload to Google Play or TestFlight, pre-release versions, forcing people to update, and signing the iPhone app in CI (no Apple signing key is stored there).
