# AGENTS.md

Instructions for every AI coding agent (and human) working in this repository.

## The rule: everything goes through Spec Kit

This repo uses [GitHub Spec Kit](https://github.com/github/spec-kit). No feature, behaviour change,
schema change or new dependency is made without a spec and a plan. Before doing anything:

1. Read the constitution: `.specify/memory/constitution.md`.
2. Find the feature in `specs/` (index: `specs/README.md`).
3. Run the Spec Kit step that matches where the feature is:

| Situation | Step |
|---|---|
| New capability that adds or changes screens, design not obvious (optional) | `/speckit-mockup` first, then `/speckit-specify` from the approved mockups |
| New capability, or a change to how the product behaves | `/speckit-specify` (or amend the existing `spec.md` first) |
| `spec.md` still has `[NEEDS CLARIFICATION]` markers | `/speckit-clarify` |
| No `plan.md` yet | `/speckit-plan` |
| No `tasks.md` yet | `/speckit-tasks`, then `/speckit-analyze` |
| Building | `/speckit-implement`, only for tasks listed in `tasks.md` |
| Changing a project-wide principle | `/speckit-constitution` |
| Bug | If the spec covers the behaviour, fix it with a test and cite the requirement (e.g. `FR-012`). If the spec is silent or wrong, amend the spec first. |

If someone asks you to "just add X", name the Spec Kit step it needs and do that step first.
The only exceptions are typo or link fixes in docs.

In Claude Code the steps are skills (`/speckit-specify` …). Other agents: follow the same
instructions in `.claude/skills/speckit-*/SKILL.md`.

## Non-negotiables (summary of the constitution)

- Arabic first, RTL by default. No hard-coded user-facing strings.
- One school = one tenant. Never read or combine data across schools.
- Access comes from verified relationships and explicit grants, re-checked at read time.
- Never rewrite history: corrections are new records with actor, time and reason.
- Database: the school context comes only from 001's unforgeable request context
  (`app.current_school_id()` and friends), never from settings. New SQL functions are revoked from
  `PUBLIC`; grant `EXECUTE` to `manbitna_app` only when the app must call it, and add it to the
  `APP_CALLABLE_FUNCTIONS` allowlist test in the same change.
- Money is integer amounts in a ledger; teacher pay is independent of tuition.
- Fictional data only in the repo, tests, demos and screenshots. No secrets in the repo.
- A feature that adds school data adds its demo data in `tools/seed/src/demo/` in the same change;
  the template coverage test (`tests/access/tests/demo_template.rs`) enforces it. A feature that adds
  a way to send something out of the product (an email, a push, an alert) gives the demo build its own
  implementation of that port, which stores the message in the demo mailbox; no demo build wires a
  real sender (`crates/app/tests/demo_mailbox.rs`).
- Access suites are modules of one test binary: a new `tests/access/tests/<name>.rs` gets a `mod <name>;` line
  in `tests/access/tests/main.rs` (a test fails when it is missing) and runs with
  `cargo test -p access-tests --test access -- <name>::`. Never add a second `[[test]]` target per file: each
  links ~75 MB and a target directory grows by gigabytes.
- A feature that adds an Android screen adds its iPhone screen in the same change (017 FR-003);
  `cargo run -p tokens -- parity` fails when the school pages or components differ.
- Stack: Rust on Cloudflare Workers (web pages rendered server-side: Askama + htmx), Postgres
  on Neon, native Android app (Kotlin, Jetpack Compose), native iPhone app (Swift, SwiftUI).
- All infrastructure is code: OpenTofu in `infra/`, applied from CI. Never change anything by
  hand in a provider's console; exceptions and runbooks are in `infra/README.md`.
  The pilot runs on free tiers: every request fits 10 ms of CPU and 50 subrequests.

## Screens

Before adding or changing a screen, read `DESIGN.md`; phone screens are checked against its
«Phone screens» rules.

## Repository map

- `.specify/`: Spec Kit constitution, templates and scripts
- `specs/NNN-feature/`: spec, checklist, and later plan, data model, contracts and tasks
- `docs/`: original product brief, director brief, technical brainstorm (background input)
- `demo/`: clickable walkthrough prototype (fictional data, not production code)
- `brand/`: logos, colours, fonts

## Commits and pull requests

Reference the feature and requirement, e.g. `feat(004): mark remaining present (FR-014)`.

Open a pull request against `main` for every change; do not push directly to `main`.
