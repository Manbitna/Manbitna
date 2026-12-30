# Tasks: 005 School Inbox, Notices and Parent App

**Input** [Specification](spec.md), [plan](plan.md), [research](research.md),
[data model](data-model.md), [contracts](contracts/), and [acceptance guide](quickstart.md).

**Tests** Write the story's tests before its implementation. Use the existing two-school access
fixture, the demo template and fictional data. Apply the 001 school and role context to every
new entry point. References such as V01 point to the checks in the acceptance guide.

**Migrations** Allocate filenames before implementation from the assigned migration ranges.
Every task adding a tenant table includes its fictional row in `tools/seed/src/demo/inbox.rs` in
the same migration change. For each new function revoke `PUBLIC`, fix definer search paths
where relevant, and update the applicable allowlist in `tests/access/src/lib.rs` if it is granted
to `manbitna_app`. Apply each migration cohort twice against clean product and demo databases.

## Phase 1 — Setup

- [x] T001 Confirm 001–003 domain interfaces, allocate product and demo migration ranges and record 004 and Android prerequisites in `specs/005-school-inbox/quickstart.md` before assigning filenames.
- [x] T002 [P] Create the feature modules and test harnesses at `crates/domain/src/inbox.rs`, `crates/db/src/inbox/mod.rs` and `crates/app/src/inbox/mod.rs`; use the existing app services, HTTP and connection abstractions.
- [x] T003 [P] Wire Android model generation for `specs/005-school-inbox/contracts/openapi.yaml` in the shared Android API module in `android/api/build.gradle.kts`. Set up response/Problem fixtures for `crates/app/tests/inbox.rs` and the Android contract decoding tests. Android generation depends on 009 T006, 001 T048 and the SDK.

## Phase 2 — Foundations

- [x] T004 [P] Add request context, cross-school, unrelated child, sibling payer, expired substitute, no-context, role switch and scope inference regressions to `tests/access/tests/inbox_access.rs` (FR-002, FR-006, FR-014, FR-016, SC-004, V04). Cover lists, counts, filters, status, history, reviews, device and outbound lookups, including verified link replacements without an access gap; stage tests with their respective endpoints.
- [x] T005 Implement shared role and relationship rules in `crates/domain/src/inbox.rs` and `crates/db/src/inbox/access.rs`: active 001 memberships, verified 002 links, 003 assignment or precise 004 group grant, archive and role-aware scope. Support-only actors and payer permissions confer no thread or recipient rights. Apply the same predicates before pagination and projection (FR-001, FR-002, FR-006, FR-014, FR-016).
- [x] T006 Add school-RLS command receipts and storage in `migrations/` and `crates/db/src/inbox/commands.rs` for `data-model.md` fields `CommandReceipt.key` and `CommandReceipt.request_and_result`; require scoped replay authority, protect sensitive values and seed fictional terminal receipts in `tools/seed/src/demo/inbox.rs`.
- [x] T007 Add shared authenticated API and web service entrypoints in `crates/app/src/api/inbox.rs` and `crates/app/src/web/inbox.rs`; add routing in `crates/app/src/lib.rs`, CSRF and command keys for web writes, no-store responses, localized Problem codes, page validation and exact role context.
- [x] T008 [P] Prepare the Rust fixtures in `tests/access/src/inbox.rs` and register the 005 demo module in `tools/seed/src/demo/mod.rs`; reuse 002 family, 003 groups and Sidr/Nour identities. Add the no-due-work demo fixture assertion to `tests/access/tests/demo_template.rs`.

## Phase 3 — US1 Two-group teacher notice (P1, MVP)

**Goal** A teacher can save a draft and publish to two owned groups.

**Independent test** V01 and V02. One guardian receives one copy with both class labels, an
equal-count audience change invalidates preview, and publishing leaves the timetable unchanged.

- [x] T009 [P] [US1] Add exact-snapshot, draft reopen, duplicate-request, grouping, teacher sender, current group/grant and read-revocation tests in `tests/access/tests/inbox_publish.rs` and `crates/app/tests/inbox.rs` (FR-002–FR-006, FR-008, SC-001, SC-005, V01–V02). Include a current verified guardian with no account, an unverified link, a recipient with two paths, and recovery after closing mid-draft under an intermittent connection.
- [x] T010 [US1] Add draft, notice and revision tables in `migrations/` and access in `crates/db/src/inbox/notices.rs` for `data-model.md` fields `Draft.owner`, `Draft.body`, `Draft.selection`, `Draft.flags`, `Draft.revision`, `Draft.published_notice`, `Notice.origin`, `Notice.published_at`, `Notice.audience_kind`, `NoticeRevision.notice`, `NoticeRevision.sequence`, `NoticeRevision.kind`, `NoticeRevision.body`, `NoticeRevision.flags`, `NoticeRevision.ack_epoch` and `NoticeRevision.actor_and_reason`. Implement US1's initial publication and append-only constraints, with seed rows in `tools/seed/src/demo/inbox.rs`.
- [x] T011 [US1] Add audience, path and intent tables in `migrations/` and `crates/db/src/inbox/audience.rs` for `data-model.md` fields `Recipient.notice`, `Recipient.context`, `RecipientPath.recipient`, `RecipientPath.basis`, `RecipientPath.class_label`, `AlertIntent.cause` and `AlertIntent.progress`. Use same-school references, indexed reads and terminal demo seed intents in `tools/seed/src/demo/inbox.rs`.
- [x] T012 [US1] Implement teacher group options, autosave CAS, canonical preview digest, same-snapshot publication and audited command replay in `crates/db/src/inbox/notices.rs`, `crates/db/src/inbox/audience.rs` and `crates/app/src/inbox/notices.rs` (FR-002–FR-006, FR-008). The committed inbox works before the outbound consumer comes online.
- [x] T013 [US1] Wire draft, options, publish, received/sent listing and detail in `crates/app/src/api/inbox.rs`; always scope current paths and exclude recipient identity from preview for FR-004, FR-006 and FR-016.
- [x] T014 [P] [US1] Build Arabic RTL compose, preview, publish and notice screens with 009 components in `crates/app/src/web/inbox.rs`, `crates/app/templates/inbox/compose.html`, `crates/app/templates/inbox/notice.html` and `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`. Support no-JS save/preview and implement session-scoped, encrypted pending-draft recovery in `static/js/inbox-draft.js` (FR-003, FR-004, FR-008).
- [x] T015 [P] [US1] Build teacher compose, preview, publish and scoped receive journeys in `android/app/src/main/java/com/manbitna/app/inbox/ComposeNoticeScreen.kt` and `NoticeScreen.kt`, backed by the generated client, shared Fluent export and session-scoped encrypted recovery in `android/app/src/main/java/com/manbitna/app/inbox/DraftRecovery.kt` (FR-002–FR-008, SC-005).

## Phase 4 — US2 Guardian receives, acknowledges and replies (P1)

**Goal** A guardian can use the inbox with no push, open a discreet push after sign-in,
acknowledge once, reply privately, and use optional fallback email.

**Independent test** V03–V04 and V10–V11. Use a notice from US1 or a fixture. Verify both demo
channels enter the publisher's demo copy mailbox, each once on replay.

- [x] T016 [P] [US2] Add authorized opening and acknowledgement race tests, child-filter and unread count tests, teacher private first contact and guardian reply isolation in `tests/access/tests/inbox_receive.rs` and `tests/e2e/inbox/notice.spec.ts` (FR-002, FR-006, FR-009, FR-011–FR-014, FR-016, SC-002–SC-004, V03–V04).
- [x] T017 [P] [US2] Add product sender/consumer and contract checks in `crates/app/tests/inbox.rs` and `crates/worker/tests/inbox_push.test.mjs` (FR-010, FR-024–FR-026, V03, V10). Cover opt-in, revoked links, expired sign-in, safe target validation, provider failure, bounded retries, duplicate batches, quota contention with invitations, and OTP reserve.
- [x] T018 [P] [US2] Expand `crates/app/tests/demo_mailbox.rs` and add `tests/e2e/demo/inbox-mailbox.spec.ts` (FR-027, SC-007, V11). Assert both new ports are demo implementations in Worker and devserver. Drive a publish to both simulated channels, verify actual in-copy rows, content, replays, second copy, reset and absence of external calls/configuration. Test that substituting either real port fails the sender guard.
- [x] T019 [US2] Add receipt schema and authorized create-once operations for `data-model.md` fields `RecipientReceipt.recipient`, `RecipientReceipt.epoch_and_event` and `RecipientReceipt.actor_at` in `migrations/` and `crates/db/src/inbox/receipts.rs`, with seeded receipts in `tools/seed/src/demo/inbox.rs` (FR-009, FR-011, FR-012). Use the same live paths for list, unread and actionable open.
- [x] T020 [US2] Add threads, events and immutable posts in `migrations/` and `crates/db/src/inbox/threads.rs` for `data-model.md` fields `Thread.origin`, `Thread.family_scope`, `Thread.destination`, `ThreadEvent.thread`, `ThreadEvent.kind`, `ThreadEvent.assignee`, `ThreadEvent.actor_and_reason`, `Message.thread`, `Message.author`, `Message.body` and `Message.sent_at`. Seed each table in `tools/seed/src/demo/inbox.rs`. Use current participation and record an audited reason before any office review page. Bound retries to the frozen page and five-minute window.
- [x] T021 [US2] Implement read, opened/ack, child filter, notice reply, teacher private first contact, single-page audit review and opaque link resolution across `crates/app/src/inbox/receive.rs`, `crates/app/src/inbox/threads.rs` and `crates/app/src/api/inbox.rs` (FR-002, FR-009–FR-014, FR-016). There is no state change on GET.
- [x] T022 [US2] Add registration, consent and dispatch schema/operations in `migrations/` and `crates/db/src/inbox/dispatch.rs` for `data-model.md` fields `DeviceRegistration.owner`, `DeviceRegistration.destination`, `DeviceRegistration.lifecycle`, `EmailPreference.owner`, `EmailPreference.enabled_at`, `Dispatch.target`, `Dispatch.progress` and `Dispatch.request_fingerprint`. Seed simulated devices and terminal work in `tools/seed/src/demo/inbox.rs`. Use a scoped 001 session/verified address lookup, revoke on sign-out, and test that purging credentials preserves the immutable dispatch key.
- [x] T023 [US2] Add the shared non-OTP mail quota transaction in `migrations/`, `crates/db/src/usage.rs` and `crates/app/src/jobs.rs` for `data-model.md` fields `MailQuotaReservation.key` and `MailQuotaReservation.capacity`. Enforce atomically for 001 invitations and 005 email at send time, reuse 001's OTP reserve, and keep the accounting free of school identifiers (FR-026).
- [x] T024 [US2] Implement school-aware Push and InboxEmail ports, bounded fan-out/dispatch, preference and scope rechecks, and generic Fluent payloads in `crates/app/src/inbox/delivery.rs`, `crates/app/src/services.rs`, `crates/app/templates/email/inbox.html` and `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` (FR-010, FR-026). Use stable IDs, keep provider acceptance distinct, and schedule durable retries under the 23-hour alert window.
- [x] T025 [US2] Implement both demo adapters and atomic deduped mailbox writes in `crates/app/src/demo/mailer.rs`, `crates/app/src/demo/inbox_delivery.rs`, `crates/db/src/demo.rs` and `migrations/demo/`. Enforce `data-model.md` fields `DemoMailboxEntry.dispatch_key` and `DemoMailboxEntry.channel_kind`. Add localized kind labels and route both adapters through the shared demo composition and `Services::outbound` for Worker and devserver (FR-027).
- [x] T026 [US2] Implement FCM and Web Push adapters and reuse the Resend adapter in `crates/worker/src/push.rs` and `crates/worker/src/lib.rs`. Use validated origins, no redirects, an expiry-aware OAuth cache, stable display IDs, revocation on permanent token errors and no endpoint/payload logging (FR-010, FR-026).
- [x] T027 [US2] Route inbox jobs by queue name in `crates/worker/src/queue.rs` and `crates/worker/src/events.rs`. Implement leases, recovery via the existing `crates/worker/src/schedule.rs` dispatcher, and the same job path with fakes or mailbox transports on `crates/devserver/src/main.rs`. Keep product and demo consumers explicit. The legacy events projector in T054 gates enabling the Events subscription (FR-010, FR-026, FR-027).
- [x] T028 [P] [US2] Define Events consumer and DLQ configuration, FCM and VAPID deployment inputs and credential-free demo wiring in `infra/modules/cloudflare/main.tf`, `infra/envs/staging/main.tf`, `infra/envs/production/main.tf`, `tools/deploy/render-wrangler.sh`, `wrangler.dev.jsonc` and `.github/workflows/deploy.yml`. Record documented bootstrap exceptions and CI secret management in `infra/README.md` (FR-010, FR-026, FR-027).
- [ ] T029 [P] [US2] Implement web read/account-switch routing, preferences, private reply/review and invitation install/continue in `crates/app/src/web/inbox.rs`, `crates/app/templates/inbox/thread.html`, `crates/app/templates/inbox/preferences.html`, `crates/app/templates/auth/invitation.html`, `static/sw.js`, `static/sw/push.js` and `static/js/inbox-push.js`. Coordinate the dispatcher with 004 and preserve its offline register behavior. The demo toggle avoids browser subscriptions (FR-009–FR-014, FR-024–FR-027).
- [x] T030 [P] [US2] Implement Android branded invite routing, the permission and token lifecycle, notification deep link, inbox child filter and unread count, opened/ack and reply/review in `android/app/src/main/java/com/manbitna/app/inbox/InboxScreen.kt`, `NotificationPreferencesScreen.kt`, `InboxMessagingService.kt` and `ThreadScreen.kt`. Use verified App Links in `android/app/src/main/AndroidManifest.xml` and serve the corresponding association via `/.well-known/assetlinks.json` in `crates/app/src/lib.rs`. Exclude Firebase production token enrollment from the demo variant (FR-009–FR-014, FR-024–FR-027).

## Phase 5 — US3 Office audiences, importance and pins (P1)

- [x] T060 [US3] Rework the web composer to choose a broad audience before applicable narrowing,
  preserving saved drafts, no-script use, authorization and preview (FR-007a).
- [ ] T061 [US3] Exercise audience transitions, narrowing and reopening in the demo browser suite
  and validate the existing publish flow (FR-007a).
- [ ] T062 [US3] Add searchable group and staff suggestions, preserve selection and no-script access,
  and exercise search, keyboard and draft recovery (FR-007b).

**Goal** The office publishes to staff or families independently and may request acknowledgement.

**Independent test** V05. A teacher/guardian has separate addressed copies and pins expire at
the school-local boundary with continued access to the notice.

- [x] T031 [P] [US3] Test all five office audience modes, selected staff role validity, importance, acknowledgement defaults, role separation and pin expiry in `tests/access/tests/inbox_office.rs` and `tests/e2e/demo/inbox-mailbox.spec.ts` (FR-001, FR-005–FR-008, SC-001, V05).
- [x] T032 [US3] Implement office authorization, staff and family selection and two-role result validation in `crates/db/src/inbox/audience.rs`; apply inclusive local-date pin ordering in `crates/db/src/inbox/notices.rs` (FR-001, FR-005–FR-008).
- [x] T033 [P] [US3] Wire office sender, audience choices, important/pin/ack controls and sent identity into `crates/app/src/web/inbox.rs`, `crates/app/src/api/inbox.rs` and `crates/app/templates/inbox/compose.html` (FR-001, FR-007, FR-008).
- [x] T034 [P] [US3] Add equivalent school office choices and stylings in `android/app/src/main/java/com/manbitna/app/inbox/ComposeNoticeScreen.kt` and `NoticeScreen.kt`, including pin date and importance labels (FR-001, FR-007, FR-008).

## Phase 6 — US4 Status, reminders and urgent calls (P2)

**Goal** The sender follows up on outstanding acknowledgements and authorised office staff can call.

**Independent test** V06. Of ten recipients, six acknowledge before the reminder and one more
before dispatch. Only the three still outstanding receive it. A permitted call adds a distinct event.

- [ ] T035 [P] [US4] Test status states and scope, outstanding-only reminders at request and dispatch, in-app reminder visibility with all external alerts off, old acknowledgement epochs, denied contact access and call logging in `tests/access/tests/inbox_followup.rs` and `tests/e2e/inbox/followup.spec.ts` (FR-018–FR-021, SC-006, V06).
- [x] T036 [US4] Add settings and reminder tables, including reminder target rows, in `migrations/` and `crates/db/src/inbox/settings.rs` and `crates/db/src/inbox/followup.rs` for `data-model.md` fields `InboxSettings.duties`, `InboxSettings.student_question_ages`, `InboxSettings.sender_corrections`, `Reminder.notice_epoch`, `Reminder.targets` and `Reminder.actor_at`. Record settings audits and seed every added table in `tools/seed/src/demo/inbox.rs`.
- [x] T037 [US4] Implement read-scoped status/history, transactional reminder targets, a scoped in-app reminder indicator on the original notice and live dispatch filters in `crates/db/src/inbox/followup.rs` and `crates/app/src/inbox/delivery.rs` (FR-018, FR-019, FR-026). Stop archived or stale-epoch reminders, including retries.
- [ ] T038 [US4] Extend 004's call audit model in `migrations/` and `crates/db/src/contact.rs` for `data-model.md` field `ContactAttempt.notice_context`. Reuse 002's scoped guardian phone lookup and 004's service, verify the addressed live child and urgent state, require the follow-up duty and `contact_visibility`, record only the number reference, and return a current authorized `tel:` URI. Require a new command if the logged number reference changed before replay (FR-020, FR-021).
- [ ] T039 [P] [US4] Add status, reminder, call, and duty settings routes in `crates/app/src/api/inbox.rs`, `crates/app/src/web/inbox.rs`, `crates/app/templates/inbox/status.html` and `crates/app/templates/inbox/settings.html`. Use the 004 contact pattern with explicit dial action (FR-018–FR-021).
- [x] T040 [P] [US4] Build status, inbox reminder indicator, urgent follow-up, dialer and duty controls in `android/app/src/main/java/com/manbitna/app/inbox/NoticeStatusScreen.kt` and `InboxSettingsScreen.kt` (FR-018–FR-021).

## Phase 7 — US5 Private office enquiries (P2)

**Goal** A private enquiry reaches the correct office assignee and can be reopened.

**Independent test** V07. Assign, reassign, resolve and reopen an enquiry. The guardian still sees
the conversation, and other staff cannot enter without the recorded review path.

- [x] T041 [P] [US5] Test enquiry creation, office notice replies, assignment handoff, backup metadata, review actor/reason visibility, a retry that cannot see newer messages or widen its page, loss of prior assignee access and reopening in `tests/access/tests/inbox_threads.rs` and `tests/e2e/demo/inbox-stories.spec.ts` (FR-013–FR-016, FR-021, V07).
- [x] T042 [US5] Implement office enquiry and reply routing, audited default assignment and takeover, participant-only posting, resolve and reply-reopen transitions in `crates/db/src/inbox/threads.rs` and `crates/app/src/inbox/threads.rs` (FR-013–FR-016, FR-021). Keep review privilege separate from office participation.
- [x] T043 [P] [US5] Expose enquiry, office queue, assignment, resolution and reassignment in `crates/app/src/api/inbox.rs`, `crates/app/src/web/inbox.rs` and `crates/app/templates/inbox/thread.html` (FR-013–FR-016, FR-021).
- [x] T044 [P] [US5] Implement family enquiry and office handover, assign, resolve and reopen controls in `android/app/src/main/java/com/manbitna/app/inbox/OfficeThreadsScreen.kt` and `ThreadScreen.kt` (FR-013–FR-016, FR-021).

## Phase 8 — US6 Correct or archive sent notices (P2)

**Goal** An authorised sender can correct a sent notice, and the office can archive it.

**Independent test** V08. A minor correction preserves acknowledgement. A significant correction
can request a new acknowledgement without deleting old versions, receipts or the original audience.

- [x] T045 [P] [US6] Add immutable correction/version, new acknowledgement epoch, stale sequence race, archived-but-scoped history and actor/time/reason audit checks in `tests/access/tests/inbox_history.rs` and `tests/e2e/inbox/notice.spec.ts` (FR-006, FR-012, FR-018, FR-022, FR-023, FR-026, V08).
- [x] T046 [US6] Implement append-only correction and archive in `crates/db/src/inbox/notices.rs` and `crates/app/src/inbox/notices.rs`. Enforce sender policy with original-group reach, preserve saved audience and receipts, create significant correction intent, record audit reason and suppress old work after archive (FR-022, FR-023, FR-026).
- [x] T047 [P] [US6] Expose correction, archive and history routes and significant correction UI in `crates/app/src/api/inbox.rs`, `crates/app/src/web/inbox.rs` and `crates/app/templates/inbox/history.html` (FR-022, FR-023).
- [x] T048 [P] [US6] Implement visible correction markers, correction/archival reason forms, and authorized version history in `android/app/src/main/java/com/manbitna/app/inbox/NoticeHistoryScreen.kt` (FR-022, FR-023).

## Phase 9 — US7 Student access and questions (P3)

**Goal** An optionally enrolled student reads addressed notices and can ask staff only under school policy.

**Independent test** V09. Only the student in the addressed group can read. A disabled age band
removes the question action and refuses direct requests.

- [x] T049 [P] [US7] Add same-group and other-group access, current role, age boundary/policy change, office enquiries about self and student-to-student denial tests in `tests/access/tests/inbox_students.rs` and `tests/e2e/demo/inbox-stories.spec.ts` (FR-001, FR-002, FR-006, FR-012, FR-017, V09).
- [x] T050 [US7] Apply student enrolment and active-account selection, self reads, acknowledgement, recipient-scoped staff replies, student self-enquiries and school-local age calculation in `crates/db/src/inbox/audience.rs`, `crates/db/src/inbox/threads.rs` and `crates/domain/src/inbox.rs` (FR-001, FR-002, FR-006, FR-012, FR-017). Require the age policy on each question or follow-up.
- [x] T051 [P] [US7] Add student notice/reply views, the self-enquiry action and authorized settings controls for age bands in `crates/app/src/api/inbox.rs`, `crates/app/src/web/inbox.rs` and `crates/app/templates/inbox/settings.html` (FR-017).
- [x] T052 [P] [US7] Wire student inbox, self-enquiries, policy-aware replies and settings in `android/app/src/main/java/com/manbitna/app/inbox/InboxScreen.kt`, `ThreadScreen.kt` and `InboxSettingsScreen.kt` (FR-017).

## Phase 10 — Cross-cutting integration and release checks

- [x] T053 [P] Test all six 004 kinds, wrong-school envelopes, current scope and attendance flag, source redaction, replay, correction to present and sweep recovery in `tests/access/tests/inbox_attendance.rs` and `crates/worker/tests/inbox_delivery.rs` (FR-028, V12).
- [x] T054 Implement the 004 projection against its event producers and current audience queries in `crates/db/src/inbox/attendance.rs`, `crates/app/src/inbox/attendance.rs`, `crates/worker/src/events.rs` and `crates/devserver/src/main.rs`. Replace the mark-only stand-in; project before processing the event, enqueue eligible push, publish localized generated text, and apply the documented cutover. Enable the Events subscription only after this projector is ready (FR-028).
  Done: `crates/db/src/inbox/attendance.rs` and `crates/app/src/inbox/attendance.rs`. Tested in
  `tests/access/tests/inbox_attendance.rs` (release to flagged guardians only, wrong-school envelope,
  replay, correction to present, reminder to the teacher of record). The texts of all six kinds are
  unit-tested; the absence and cover audiences and the sweep recovery have no database test yet.
- [x] T055 [P] Check fictional rows and UUID/time remapping for all new tenant tables, including history, settings and reminders, no due seeded intents and empty fresh mailboxes in `tools/seed/src/demo/inbox.rs` and `tests/access/tests/demo_template.rs` (FR-027, SC-007, V11).
- [ ] T056 [P] Check translated Arabic RTL rendering, bidi/focus order, Web Push modules, Android notification and usable-home budgets in `tests/e2e/inbox/rtl.spec.ts` and `android/app/src/androidTest/java/com/manbitna/app/inbox/InboxFlowTest.kt`. Export Fluent with `tools/i18n-export/src/main.rs` and record Arabic-speaking school-user approval for inbox, error, push and email copy in `specs/005-school-inbox/quickstart.md` (FR-003, FR-010, FR-025–FR-027, V13–V14).
- [ ] T057 Run the contract and feature gates, both build editions, 41 and 500 recipient budget checks, failure/retry load, and pilot timings. Record observed results, queue and provider usage and Android download size in `specs/005-school-inbox/quickstart.md` (SC-001–SC-007, V13–V14).
- [ ] T058 Confirm the platform data-handling decision covers FCM, Web Push and fallback email, sign-in identity, deletion/retention and transfer before any real school data is used. Record CI rollout, late event recovery, privacy approval and qualified provider exceptions in `infra/README.md` and `specs/005-school-inbox/quickstart.md` (FR-010, FR-026–FR-028).

## Dependencies and parallel examples

Foundations precede story implementation. The US1 two-group send and received notice are
the MVP. US2 builds receipt, thread and transport primitives. US3 uses the US1 composer and
US2 acknowledgement. US4 requires published notices and US2's receipt and dispatcher.
US5 builds on US2's thread model and US4's duty settings. US6 uses US2's receipt model and
US4's correction policy. US7 uses the audience, receipts, office routing and student settings.
The 004 bridge requires US1/US2 and the relevant 004 producers and access functions. Register
call integration starts after 004's contact-attempt service. Use fixture notices and threads
for each independent check. Run release validation after both clients and all story gates.

- US1: T014 web and T015 Android after shared behavior and contract wiring.
- US2: T016–T018 tests can be prepared independently. T028 infra is independent of T029 web
  and T030 Android once entrypoints and queue/transport contracts are in place.
- US3: T033 web/API and T034 Android after T032.
- US4: T039 web/API and T040 Android after T037–T038.
- US5: T043 web/API and T044 Android after T042.
- US6: T047 web/API and T048 Android after T046.
- US7: T051 web/API and T052 Android after T050.

Deliver increments in priority order. Begin with US1 internally, add US2 before enabling
external alerts, then add school office journeys and remaining stories. Tasks sharing routes,
catalogs or the demo template are integrated in order even when their other work can overlap.

## Local verification and dependency boundaries

- T029 covers web alert preferences, the scoped opener, sign-in retry, teacher first
  contact, and the optional install action on the invitation. Its final merge with
  004's offline register service worker is pending.
- T035 and T039 cover reminders, recipient status and office duty settings locally.
  Their urgent call portions require T038 and the 004 contact-attempt service.
- T040 implements Android status, reminder badges and duty controls. The dialer uses the
  contract's authorized call response. T038 and T039 must land before the server offers calls.
- T056 and T057 have locally verified Arabic rendering, exported strings, WebAssembly
  checks for both editions, adapter tests, recipient-size checks and product and demo
  browser coverage. Both Android editions build and instrumentation compiles.
  Device execution, field copy review and staging measurements remain open.

## Phase 11: Foundation for 038–040 (2026-12-20)

Convergence pass for the 2026-12-20 amendment (User Story 8, FR-029 to FR-036, SC-008). Today the code has no per-pupil audience (`inbox_notices.audience_kind` allows `groups`, `all_guardians`, `all_staff`, `selected_staff`, `teachers_only`, `attendance` in `migrations/0050_school_inbox.sql`) and no child-specific item. Every row below is `missing`. Item types (038 presence requests, 040 behaviour notes) are built in their own features on top of these tasks.

- [X] T063 Add `migrations/0085_inbox_child_items.sql`: a `pupils` audience kind, the per-pupil guardian selection kept with the send (pupil, guardian, ticked or unticked, actor, time), and a child-specific item record tied to one notice and one pupil with an item type code, an open or closed state and its closing time. Enable tenant RLS, revoke new functions from `PUBLIC`, grant `manbitna_app` only what the app calls, and add those to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs` per FR-029, FR-030, FR-032 (missing)
- [X] T064 Resolve the per-pupil default recipients in `crates/db/src/inbox/audience.rs` and `crates/db/src/inbox/audience.sql`: every guardian with a current verified 002 link, a narrowing hook an item type can supply, a sender reach of any enrolled pupil for school administration and, for a teacher, pupils of an assigned group or of a group under a current 004 cover assignment per FR-029, FR-002 (missing)
- [X] T065 Build the per-pupil preview in `crates/db/src/inbox/audience.rs` and `crates/app/src/inbox/`: guardian names and relationships for school administration, counts only for a teacher, untick and tick recorded with actor and time, a flagged pupil with no recipient that needs confirmation, and the same send-time snapshot and digest check as FR-004 per FR-030, US8/AC1, US8/AC2 (missing)
- [X] T066 Publish one copy per pupil in `crates/db/src/inbox/notices.rs` and `crates/db/src/inbox/publish.sql`: no FR-005 merge for child-specific items, no other pupil, recipient list, count or other family's answer in a copy, and an ordinary per-pupil notice that shows a guardian only their own children's class labels per FR-031, FR-036, US8/AC3 (missing)
- [X] T067 Keep child-specific items out of الرسائل in `crates/db/src/inbox/read_notice.sql` and `crates/db/src/inbox/access.rs` (list, unread count, child filter), and add the guardian queries for the Home open items (open urgent presence requests first, then newest first) and the child's-page list (open first, then past, newest first), re-checking the qualifying link at each read per FR-033, FR-009, FR-011, US8/AC4, US8/AC5 (missing)
- [X] T068 Reuse 005's tracking, reminders, corrections, calling and private reply for child-specific items in `crates/db/src/inbox/followup.rs`, `crates/db/src/inbox/revisions.rs` and `crates/db/src/inbox/threads.rs`: a reminder shows on the Home card and the child's-page entry, and the private reply goes to the participant the item type names (040: the note's author) per FR-032 (missing)
- [X] T069 Deliver child-specific items in `crates/app/src/inbox/delivery.rs` and `crates/db/src/inbox/dispatch.rs`: an opaque locator that opens the item, never the email fallback, guardians only (no student account, guardian context for a dual role), and the demo mailbox through `crates/app/src/demo/inbox_delivery.rs` per FR-034, FR-035, FR-027 (missing)
- [X] T070 Expose the per-pupil audience, the preview and the guardian item lists in `crates/app/src/api/inbox.rs` (its `routes`, merged in `crates/app/src/api/mod.rs`), and add them to `specs/005-school-inbox/contracts/openapi.yaml`, `ios/ManbitnaAPI/Sources/Inbox005/openapi.yaml` and `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt` per FR-029, FR-030, FR-033 (missing)
  Done 2026-12-20: server routes and contract (server worker), Android `InboxApi.kt`, iPhone `Inbox005` synced (`sync-contracts.sh --check` clean).
- [X] T071 Add the per-pupil audience to the web composer (pupil search, per-pupil guardian rows for the office, counts for a teacher, the no-recipient flag) in `crates/app/templates/inbox/compose.html` and `static/css/components.css`, keyboard-operable and Arabic-normalised like FR-007b, with labels in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl` per FR-030, FR-007a (missing)
- [X] T072 Add the guardian's generic Home card slot and the child's-page list section that item types fill, on Android (`android/app/src/main/java/com/manbitna/app/home/family/FamilyHomeScreen.kt`, `android/app/src/main/java/com/manbitna/app/family/ChildProfileScreen.kt`) and iPhone (`ios/Manbitna/Home/FamilyHomeView.swift`, `ios/Manbitna/Home/FamilyHomeModel.swift`, `ios/Manbitna/Pages/Family/FamilyProfileViews.swift`) in the same change, passing `cargo run -p tokens -- parity` per FR-033, 017 FR-003 (missing)
  Done 2026-12-20: Android `FamilyHomeScreens.kt` (the real guardian Home; `FamilyHomeScreen.kt` is the child chooser), `ChildProfileScreen.kt`, `ChildItemViews.kt`; iPhone `FamilyHomeView.swift`, `FamilyProfileViews.swift`, `ChildItems.swift`. Parity passes. No device run.
- [X] T073 Add `tests/access/tests/inbox_child_items.rs` with its `mod inbox_child_items;` line in `tests/access/tests/main.rs`: unrelated family, sibling under another payer, ended link, teacher outside reach, expired cover, dual role, student account, second school, untick recorded, no merge, never in الرسائل per SC-008, FR-031, Access Boundaries (missing)
- [X] T074 Seed a fictional per-pupil notice and its per-pupil selection in `tools/seed/src/demo/`, bump `VERSION` in `tools/seed/src/demo/mod.rs`, and keep `tests/access/tests/demo_template.rs` passing per FR-036, constitution demo-data rule (missing)
- [X] T075 On Android and iPhone, show a selected-pupils draft or notice correctly in the existing notice composer and draft screens, read-only: «تلاميذ محدّدون (n)» with the pupils' names (`inbox-audience-pupils-readonly`) and a hint that the audience is changed on the web (`inbox-audience-pupils-web-hint`); the phones never save it back as another audience and offer no pupil picker (028 FR-015 does not require one); tests on both apps per FR-029, 028 FR-016 (missing)
  Done 2026-12-20: Android `ComposeNoticeScreen.kt` (`PupilsAudienceTest`), iPhone `ComposeViews.swift` and `DraftRecovery.swift` (which would otherwise have saved a pupils draft back as groups; `ComposeModelTests`). Unit tests only, no device run. A phone cannot publish a draft with a flagged no-recipient pupil (no `confirmNoRecipient` on phones); the server refuses it with 422 `pupils_unconfirmed`, and both phones show `inbox-publish-pupils-no-recipient` in their existing error banner (Android `InboxControls.kt`, test in `PupilsAudienceTest`; iPhone `InboxCore.swift`, test in `ComposeModelTests`).

## Phase 12: Notices reach people, threads read as conversations (2026-12-29)

Server and web first; the phones follow the same contract.

- [X] T076 Refuse an empty audience and count guardians left out for an unverified link in `crates/db/src/inbox/audience.sql`, `publish.sql` and `audience.rs`; web review, drafts confirmation, JSON (FR-037)
- [X] T077 No preselected audience on the web, first save from `compose` with recovery, review instead of the form, sent confirmation (FR-038, FR-039, FR-040)
- [X] T078 Current assignee in the thread summary; the same person changes nothing; confirmation (FR-015)
- [X] T079 A second reply continues the thread; the notice links it (FR-042)
- [X] T080 Family view without events, oldest first, header and own-message marks (FR-043)
- [X] T081 Child, subject, other party, kind and last message on every thread row; search (054 FR-017, FR-019)
- [X] T082 `inbox_thread_reads` in `migrations/0135_thread_reads_and_role_titles.sql`, unread counts and demo rows (FR-043, 054 FR-020)
- [X] T083 Adult learners write to the office; `canMessageSchool` for the family home (FR-017)
- [X] T084 Pupils in recipient status and reminders for the unopened (FR-019)
- [X] T085 Sent list without automated notices, with the author for the office (FR-041)
- [X] T086 Correction and archive on the notice, reply in a sheet, history read only (FR-044)
- [X] T087 One tab row in الرسائل, pupils in the recipient picker, class notice from the group page, settings errors in place, role titles, no partner teaser (054 FR-014, FR-018, FR-022)
- [ ] T088 Android and iPhone: the same screens from the contract (017 FR-003)

Remaining mobile push integration and validation are tracked in [037 T059–T061](../037-mobile-push-notifications/tasks.md).
