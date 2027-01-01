# Research: 055 gradual rollout (2026-12-27)

## Reading flags from Rust

**Decision**: the `open-feature` crate (0.3) with our own `FeatureProvider` over the Workers Flagship binding, bound with `wasm-bindgen`.

**Rationale**: founder's choice; standard interface, no API token, no HTTP call per evaluation.

**Alternatives**: `cloudflare-flagship` 0.7.1 fails to compile for `wasm32-unknown-unknown` (15 errors, reqwest and `Send`). REST or OFREP over `fetch` costs subrequests and a token. A trait of our own saves one dependency but is not standard.

**Checked**: `open-feature` passes `cargo check` for wasm32. Not linked or size-measured.

## Flagship facts

| Topic | Finding |
|---|---|
| Status | Public beta since 2026-05-26 (Cloudflare blog) |
| Price, free plan | **Not documented** |
| Binding | `getBooleanDetails(key, default, context)` returns value, reason, errorCode |
| Context | strings, numbers, booleans, nested values; `targetingKey` buckets rollouts |
| Propagation | up to 30 seconds |
| Local dev, subrequest counting, context retention | Not documented |
| OpenTofu | `cloudflare_flagship_app`, `cloudflare_flagship_flag` exist in 5.27 with string variations only |

## String variations

**Decision**: flags serve `on` or `off` as strings, read with `getStringDetails`.

**Rationale**: the repo stays on provider 5.27 because 5.28 removes `cloudflare_registrar_domain`, which production still declares. Booleans would need 5.30.

## Two flags, not one

**Decision**: `voice-lessons` (school) and `voice-lessons-teachers` (narrowing, default on).

**Rationale**: FR-003 needs a school answer with no teacher in hand. In one flag, teacher conditions never match without a teacher, so a narrowed school would look unreleased.

## Ending lessons

**Decision**: keep the existing cron (*amended 2027-01-01*: every 10 minutes during the school day, hourly outside it; 001 R16). Admission and join check the release at once; the sweep closes rooms of withdrawn lessons.

**Rationale**: one cron per Worker (001 R16). Spec FR-007 changed from 2 to 10 minutes accordingly.

## Local, tests, demo

**Decision**: a static provider. Demo: always on. Development: `RELEASE_OVERRIDES` variable, read only when `ENVIRONMENT=dev`. Staging and production: the binding only; a missing binding means undecidable.

## Open before release

- Price and free-plan availability (FR-014 authorises no spending).
- Data handling of evaluation context.
- That a rule whose percentage rollout misses falls through to the next rule (quickstart step 4).
