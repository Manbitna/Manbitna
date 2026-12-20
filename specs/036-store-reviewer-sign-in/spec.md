# Feature Specification: Store reviewer sign-in

**Feature Branch**: `036-store-reviewer-sign-in`

**Created**: 2026-12-19

**Status**: Draft

**Input**: User description: "Let Google Play (and later App Store) reviewers sign in to the production phone app without receiving the emailed one-time code, as narrowly as possible."

Depends on 001 (sign-in codes, FR-008, FR-009), 010 (fictional data) and 034 (Play release). Makes one
exception to 001 FR-008.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A store reviewer signs in to the app (Priority: P1)

A Google Play reviewer installs the production Android app. The Play Console "App access" form gives
them a reviewer email address and a code. They type the email, ask for a code, type the code they were
given, and land on the home screen of a fictional school. No email is sent and nobody at Manbitna has
to be awake.

**Why this priority**: Without it, Google cannot review the app, because every sign-in needs a code
sent to an inbox the reviewer does not have.

**Independent Test**: With the reviewer setting present, sign in from the production app with the
reviewer email and the configured code; the fictional reviewer school opens.

**Acceptance Scenarios**:

1. **Given** the reviewer setting is present, **When** someone asks the app for a code for the
   reviewer email and then types the configured code, **Then** they are signed in as the reviewer
   account, a member of the reviewer school only.
2. **Given** the reviewer setting is present, **When** a code is requested for the reviewer email,
   **Then** no email is sent.
3. **Given** the reviewer setting is present, **When** a code is requested for any other email,
   **Then** that person gets a random code by email exactly as before.

---

### User Story 2 - The founder turns reviewer access on and off (Priority: P2)

The founder sets the reviewer email and code before submitting a release and removes or changes them
afterwards. Nothing needs to be built or deployed.

**Why this priority**: Keeps the exception open only while a review needs it.

**Independent Test**: Remove the setting; a code request for the reviewer email now sends a random
code by email and the old code no longer works.

**Acceptance Scenarios**:

1. **Given** the setting is absent (the default), **When** anyone signs in, **Then** sign-in behaves
   exactly as 001 describes.
2. **Given** the code is changed, **When** the old code is typed, **Then** it is refused.

### Edge Cases

- The reviewer code is typed wrong five times: the code locks as for anyone (001 FR-009); asking for a
  new code works again.
- A code is asked for too often: the usual rate limits refuse it.
- The reviewer email is used on the web sign-in page: it gets the ordinary emailed code; the fixed code
  never works on the web.
- The setting is malformed (no separator, code not six digits, email not valid): the exception is off
  and sign-in behaves as 001 describes.
- The reviewer email is invited to a real school by mistake: the reviewer still sees only the schools
  their account belongs to; the runbook forbids that invitation and the setup check lists the account's
  schools.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The product MUST accept a single optional reviewer setting holding one email address
  and one six-digit code, kept only in the deployment's secret store. When it is absent or malformed,
  sign-in MUST behave exactly as 001 FR-008 and FR-009 describe.
- **FR-002**: Only a code request through the app sign-in API (the one the Android and iPhone apps use) for exactly the reviewer
  email (compared as 001 compares addresses) MUST issue the configured code instead of a random one,
  and MUST NOT send an email.
- **FR-003**: While reviewer access is on, the web sign-in MUST refuse the reviewer email (no code is
  issued or accepted there), so the reviewer code never opens a web session.
- **FR-004**: The configured code MUST follow every rule of other codes: 10-minute validity, single
  use, lock after five wrong attempts, rate limits and the sign-in record of 001.
- **FR-005**: The reviewer account MUST be an ordinary member of one dedicated fictional reviewer
  school with fictional data only (010), and MUST NOT belong to any real school.
- **FR-006**: Removing or changing the setting MUST take effect without a new build or deploy of the
  apps.
- **FR-007**: The reviewer code MUST NOT appear in the repository files, logs or emails; it lives only in
  the CI configuration (a repository variable readable by repository admins), the Worker's secrets and
  the store consoles' reviewer-access forms.
- **FR-008**: The reviewer school MUST hold the same kind of fictional content as the demo school
  (people, groups, timetable, attendance, inbox), so a reviewer sees a working school; writing it twice
  MUST NOT duplicate it.
- **FR-009**: The runbook MUST describe setting up the reviewer school and account, filling the Play
  Console App access form, and turning the access off after a review.

### Key Entities

- **Reviewer setting**: one email address and one code; absent by default.
- **Reviewer school**: a fictional school with fictional people, holding the reviewer account.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A reviewer with only the Play Console instructions signs in and reaches a home screen in
  under 2 minutes, with no help from Manbitna.
- **SC-002**: With the setting absent, 100% of existing sign-in tests pass unchanged.
- **SC-003**: No address other than the reviewer email, and no web sign-in, can ever succeed with the
  configured code (covered by tests).
- **SC-004**: Turning access off takes one change in the secret store and under 5 minutes.

## Assumptions

- Google Play requires reviewers to use the production app, so the demo build (010) is not enough.
- One reviewer account is enough for Google and later Apple; Apple's form takes the same email and code.
- The reviewer school and its fictional data are written by the production deploy, reusing the demo
  school's data (010), only while reviewer access is set up; the same run makes the reviewer email its
  director.
- The reviewer account is the reviewer school's director, so reviewers can reach every function the store listing (034) shows.
