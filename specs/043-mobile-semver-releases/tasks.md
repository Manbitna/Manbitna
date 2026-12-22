# Tasks: Versioned releases of the phone apps

- [x] T001 [US1] Write `.github/scripts/mobile_release.py` (`next`, `notes`, `--test`) and run its tests in the `changed paths` job of `.github/workflows/ci.yml` (FR-001, FR-005)
- [x] T002 [US1] Change `.github/workflows/android-release.yml`: `bump` input, `main` only, tag and release page after the bundle; update the 034 contract (FR-003, FR-004, FR-006, FR-008)
- [x] T003 [US2] Create `.github/workflows/ios-release.yml` (FR-003, FR-004)
- [x] T004 [US2] Create `ios/scripts/archive.sh` and check the version inside an unsigned archive (FR-006, FR-007)
- [x] T005 Update the runbook in `infra/README.md` and the index in `specs/README.md` (FR-002)
- [ ] T006 After merge: run one Android and one iPhone release, compare tag, page and build (SC-001, SC-003)
