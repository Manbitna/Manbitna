# Implementation Plan: Versioned releases of the phone apps

**Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

## Summary

Git tags hold the versions. A small Python script computes the next one and writes the notes; two manual workflows use it.

## Technical Context

GitHub Actions, Python standard library (as `ci_changes.py`), `gh`, Gradle, Xcode. No new dependency or secret, no schema or screen change.

## Constitution Check

Pass. No user-facing text, school data or infrastructure resource. The tag job is the only one with write access to the repository, and it reads no production secret.

## Design decisions

- **Tags, not a version file**: `main` accepts changes only through pull requests, so a committed version would need one per release. `0.1.0` in Gradle and `Base.xcconfig` stays as the value of local builds.
- **Android stays in `android-release.yml`**: its version code is `1000 + run number`, and the run number belongs to the workflow file. A renamed or merged file would restart at 1 and Google Play would refuse the bundle.
- **iPhone build number**: the number of commits up to the tag. It only grows on `main`, whose history is linear.
- **iPhone job does not build**: the `ios release size` job of `ci` already builds the Release configuration, and signing happens on the founder's Mac.
- **Notes**: `git log` limited to the app's folder and `locales/`. GitHub's generated notes cannot filter by path and would mix the two apps.

## Structure

```text
.github/scripts/mobile_release.py      # next version and notes, with its own tests
.github/workflows/android-release.yml  # version → signed bundle → tag
.github/workflows/ios-release.yml      # version → tag
ios/scripts/archive.sh                 # archive a tagged commit
infra/README.md                        # runbook
```
