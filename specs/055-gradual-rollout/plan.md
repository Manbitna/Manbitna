# Implementation Plan: Gradual feature rollout

**Branch**: `055-gradual-rollout` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

Release 052 live voice per school and per teacher with two Flagship flags, read through `open-feature` and our own provider over the Workers binding. Replaces `VOICE_LIVE_ENABLED`. See [research.md](research.md), [data-model.md](data-model.md), [contracts/flags.md](contracts/flags.md), [quickstart.md](quickstart.md).

## Technical Context

**Language/Version**: Rust, `workers-rs` 0.10, wasm32. **Dependencies**: `open-feature` 0.3 (new), `wasm-bindgen`, `js-sys`.
**Storage**: one Postgres check constraint. **Testing**: `cargo test`, render-wrangler test, `tofu plan`.
**Platform**: Cloudflare Workers Free. **Constraints**: 10 ms CPU, 50 subrequests, at most two evaluations per lesson per request.
**Scale**: pilot, one to a few schools.

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | No new strings |
| II Tenant | Each decision takes one school from the request or job context |
| III Access | Release only narrows; 052 checks unchanged. Negative tests: other school, other teacher, substitute |
| IV History | `withdrawn` close reason, audited |
| VII Push | No new notification |
| VIII Simplicity | New dependency and service justified below |
| Data protection | Two opaque UUIDs leave; retention by Flagship undocumented |
| Free tier | **Open**: price undocumented. Production release waits for it |
| Infrastructure as code | Dashboard targeting allowed by constitution 2.1.0; app, flags and defaults in OpenTofu |

Post-design: unchanged.

## Design

- `crates/app/src/release.rs`: builds the OpenFeature client once from an injected provider (`Config`), and answers `school(school)` and `lesson(school, host_membership)` with on, off or unknown. A demo build answers on without calling the provider. Uses the details call so errors stay distinct from off. Holds the static provider.
- `crates/worker/src/flagship.rs`: `FeatureProvider` over `env.FLAGS`, with `worker::send` wrappers. Boolean only; other types return an error.
- `Config.voice_live` becomes "voice provider configured". Each current use also asks `release`: home, family cards, teacher groups, director settings, notification preferences (web and API), lesson alert sending (`voice_alerts.rs`, `inbox/delivery.rs`), and every voice route.
- `crates/worker/src/voice_lessons.rs`: the sweep evaluates each open lesson of the school and closes those explicitly off (`db::voice_lessons::withdraw`). It no longer takes `enabled` from the environment; a missing provider configuration behaves as before.
- Operator school page: show each member's membership id so it can be pasted into a rule.
- Infrastructure: new `infra/modules/flagship` used by staging and production; string variations, so the Cloudflare provider stays on 5.27; "Flagship Write" for the CI token in `bootstrap` (the owner runs `infra-bootstrap.yml` before the merge, or the staging apply fails); app id through outputs to `render-wrangler.sh`; exception and runbook in `infra/README.md`.
- Remove `VOICE_LIVE_ENABLED` from the runtime, `deploy.yml` and the README.

## Rollout order

Removing the variable turns live voice off until a school is released in the dashboard. Release the intended schools right after the first deploy.

## Project Structure

```text
specs/055-gradual-rollout/   plan, research, data-model, quickstart, contracts/flags.md
crates/app/src/release.rs
crates/worker/src/flagship.rs
migrations/NNNN_voice_withdrawn.sql
infra/modules/flagship/
```

## Complexity Tracking

| Addition | Why | Simpler alternative rejected because |
|---|---|---|
| `open-feature` | Founder asked for the standard interface | Own trait is not standard |
| Flagship service | Per-school, per-teacher release without deploys | An environment variable is all or nothing; a table of our own needs an operator screen |
