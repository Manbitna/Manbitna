# Feature Specification: Gradual feature rollout · فتح الميزات تدريجيًا

**Feature Branch**: `055-gradual-rollout`

**Created**: 2026-12-27

**Status**: Draft

**Input**: Founder request: introduce Cloudflare Flagship so some features, starting with the 052 voice lessons, can be opened up gradually.

The founder chose the product, so this spec names it. Decisions taken on 2026-12-27: release by school, then optionally by teacher; flags and their application declared as code, with targeting changed in the provider's dashboard; the flag replaces `VOICE_LIVE_ENABLED`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open a feature to chosen schools (Priority: P1)

The owner releases live voice lessons to one school, then to more, without deploying. Schools outside the release see no sign of the feature.

**Why this priority** — School is the unit of the product. This alone replaces the environment switch.

**Independent Test** — With two fictional schools, release to one and check both. Withdraw and check again.

**Acceptance Scenarios**

1. **Given** a feature released to no school, **When** anyone signs in, **Then** no entry point, setting, notification preference or page for it is offered, and a direct request is refused.
2. **Given** school A is released and school B is not, **When** both directors open settings, **Then** only A sees the voice setting. A's director still has to opt in.
3. **Given** a release by percentage of schools, **When** the percentage rises, **Then** schools already included stay included.
4. **Given** a live lesson, **When** the owner withdraws the school, **Then** new lessons and joins are refused at once and the live one ends for everyone at the next cleanup run.

### User Story 2 - Try with some teachers first (Priority: P2)

Inside a released school, the owner limits the feature to named teachers or a percentage of teachers, then widens it.

**Why this priority** — Useful once a school is released; the first release works without it.

**Independent Test** — Release a school with one of two teachers. Start a lesson as each.

**Acceptance Scenarios**

1. **Given** teacher 1 is included and teacher 2 is not, **When** each opens an assigned group, **Then** only teacher 1 is offered a lesson.
2. **Given** teacher 1's live lesson, **When** an invited pupil or guardian opens it, **Then** they can join whatever the release says about them.
3. **Given** a substitute covering teacher 1's group, **When** the substitute is not included, **Then** they are offered no lesson. The substitute's own inclusion decides.

### Edge Cases

- The flag service cannot answer: no new lesson starts. Live lessons stay visible, joinable and run to their normal deadline; only an explicit "off" ends them.
- A flag is missing or has a value of the wrong type: treated as off.
- The release changes between the teacher opening the start screen and confirming: the start is refused and nothing is sent.
- An alert already delivered for a lesson ended by withdrawal admits nobody (052 FR-008).
- A person with roles in a released and an unreleased school: each school is decided on its own.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The owner MUST be able to release a gated feature per environment to named schools or a percentage of schools, without deploying or changing code.
- **FR-002**: The owner MUST be able to narrow a released school to named teachers or a percentage of its teachers. With no narrowing, every teacher in a released school has the feature.
- **FR-003**: Anything that depends only on the school (the director's setting, notification preferences) MUST follow the school's release, regardless of teacher narrowing.
- **FR-004**: Invited pupils and guardians MUST follow the lesson's host. They are never targeted individually.
- **FR-005**: Release only hides or offers a feature. It MUST NOT grant access: school opt-in, roles, assignments, cover and relationships are checked as before.
- **FR-006**: The release MUST be checked on the server when a feature is offered and again when it is used, on every client and the assistant connector.
- **FR-007** *(amended 2027-01-01)*: A feature that is off, unknown or undecidable MUST NOT start anything new. An explicit off MUST refuse new joins at once and end live lessons at the next cleanup run: in production within 10 minutes from 06:00 to 17:59 UTC and within an hour at other times; on staging, at the daily run. A cleanup run handles a bounded number of schools and rooms, so these times hold at pilot scale. No lesson alert is sent for a lesson that is explicitly off. When the release cannot be decided, a lesson already live keeps its invitation card and can still be joined.
- **FR-008**: The live voice release MUST replace `VOICE_LIVE_ENABLED`, which is removed. An environment missing the voice provider's configuration still offers no voice.
- **FR-009**: Only opaque school and teacher identifiers MAY be sent to the flag service. No names, contacts, pupil or guardian data.
- **FR-010**: Each gated feature and the flag service's application MUST be declared as infrastructure code, separately for staging and production. Who is targeted is changed in the provider's dashboard, recorded as an exception in the infrastructure notes, and an infrastructure apply MUST NOT undo those changes (constitution 2.1.0, Infrastructure as code).
- **FR-011**: A newly declared flag MUST start off everywhere.
- **FR-012**: The demo MUST NOT contact the flag service. Its simulated lessons stay available to every demo school.
- **FR-013**: Local development and automated tests MUST be able to set each release on or off without the flag service.
- **FR-014**: The design MUST stay within the free tier and the per-request limits of the constitution. No spending is authorised.

This spec amends 052 FR-019: operator enablement of live voice is the release described here.

No new communications: releasing or withdrawing sends no notification (constitution VII). Pupils learn of lessons through 052's alerts.

### Key Entities

- **Gated feature** — A named feature that can be on or off for a school and, inside it, a teacher. Defined per environment.
- **Release** — Who the feature is on for. Held by the flag service, not in school data.

## Success Criteria *(mandatory)*

- **SC-001**: The owner releases or withdraws a school in under 1 minute, with no deploy, new starts and joins follow within 1 minute, and a withdrawn school's live lessons are closed within the times of FR-007.
- **SC-002**: Across two schools and two teachers, no unreleased person can see or start a lesson on any client or by direct request.
- **SC-003**: Every invited pupil and guardian of an included teacher's lesson can join.
- **SC-004**: With the flag service unreachable, ordinary school work is unaffected and no new lesson starts.

## Assumptions

- Only live voice lessons are gated at first. Later features reuse the same mechanism in their own specs.
- Flag changes are attributable through the provider's change history, not the school audit trail.
- The owner is the only person with access to the provider's dashboard.
- Before planning is accepted, confirm Flagship's price, free-tier availability, release status and data handling. Its public docs did not state them on 2026-12-27.
- Planning must settle how the server (Rust on Workers) reads flags; the provider documents no native Rust binding.
- Dependencies: 052 voice lessons, 001 identity, 010 demo, 037 and 050 notification preferences.
