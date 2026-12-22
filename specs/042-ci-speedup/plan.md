# Implementation Plan: Fast, Trustworthy CI

**Branch**: one per delivery step | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

## Summary

Six steps, one pull request each, detailed in [docs/plans/ci-speedup.md](../../docs/plans/ci-speedup.md): green main and gate, cache, compile once, selection, one macOS job, flakes.

## Technical Context

GitHub Actions (`.github/workflows`), `.github/scripts/ci_changes.py`, OpenTofu GitHub provider in `infra/`, Rust workspace, Playwright, Gradle, Xcode. New CI-only tool in step 3: `cargo-nextest`.

## Constitution Check

No product behaviour, schema or user-facing change. Infrastructure stays code (the required check is declared in `infra/`). No secrets added. Tests are never weakened.

## Design decisions

- **Gate**: `ci-ok` uses `if: always()` and fails on any `failure` or `cancelled` in `needs`; skipped jobs pass.
- **Deploy gating**: `ci.yml` calls `infra.yml` after `ci-ok` on a push to `main` (simpler than `workflow_run`: same commit and event, no checkout override). The required check is a second ruleset in `infra/modules/github`; it takes effect at the next production apply.
- **Compile once**: nextest archive; test jobs run it without compiling.
