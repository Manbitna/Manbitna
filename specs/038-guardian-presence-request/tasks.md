# Tasks: Guardian Presence Request

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md),
[contracts/push-and-cards.md](contracts/push-and-cards.md), [quickstart.md](quickstart.md).

**Tests**: included; the spec (SC-005, SC-006, FR-044) and the constitution require them.

**Format**: checkbox, task id, optional `[P]`, optional `[F]`, story label `[USn]` in story phases, then the description with file paths.

- **[P]**: parallel-safe (different files, no incomplete dependency).
- **[F]**: needs the foundation merged first (005 FR-029–FR-036 child-specific items and per-pupil
  audience; 037 FR-015–FR-022 categories; 027 FR-028–FR-033 and 033 FR-020 «يحتاج انتباهك»). 038 only
  registers its item type, card types and push events on top; it never rebuilds those pieces.
- **Layers** inside each phase: DB · Server/web · API/MCP · Android · iOS · Tests. Layers run in
  parallel once the phase's DB and API contract tasks are done.
- Shared files are listed in [plan.md § Shared files](plan.md#shared-files); a task touching one says so.
- Progress % = checked boxes / all boxes in this file.

## Phase 1: Setup

- [X] T001 Confirm the foundation's merged contracts (child-item registration API, category keys, card-type registration, attention endpoint) and record the exact names 038 uses in `specs/038-guardian-presence-request/checklists/implementation.md`
- [X] T002 [P] Add module `Presence038` to `ios/ManbitnaAPI/Package.swift` and the pair `Presence038:038-guardian-presence-request` to `ios/ManbitnaAPI/sync-contracts.sh`, run it to create `ios/ManbitnaAPI/Sources/Presence038/openapi.yaml` with its `openapi-generator-config.yaml` (shared, append)
- [X] T003 [P] Add `presence-*` Arabic, French and English strings (reasons, answers gendered via the `role-guardian-gendered` pattern, states, buttons, card titles, print page, errors) to `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` (shared, append; FR-042)

## Phase 2: Foundational (blocks every story)

### DB

- [X] T004 Write `migrations/0085_presence_requests.sql` (shared, new file; number fixed at merge, after T005's): tables `presence_requests`, `presence_request_groups`, `presence_request_slots`, `presence_answers`, `presence_handovers`, `presence_request_events` with every field and check of data-model.md (`presence_requests.urgency`, `presence_requests.reason`, `presence_requests.note`, `presence_requests.waiting_place`, `presence_requests.subject`, `presence_requests.message`, `presence_requests.slot_policy`, `presence_requests.reply_by`, `presence_requests.state`, `presence_requests.next_escalation_at`, `presence_requests.escalation_level`, `presence_request_groups.waiting_place`, `presence_request_groups.excluded`, `presence_request_slots.duration_min`, `presence_answers.kind`, `presence_answers.eta_min`, `presence_answers.other_name`, `presence_answers.other_relationship`, `presence_answers.source`, `presence_handovers.collector_kind`, `presence_handovers.collector_name`, `presence_handovers.collector_relationship`, `presence_request_events.kind`), the partial unique index for one open urgent request per pupil (FR-008), `app.enable_tenant_rls` on each table, no `UPDATE`/`DELETE` grant on the history tables; one request per pupil (FR-001); `presence_requests.group_id` and `presence_requests.cancelled_session_id` set only for group requests (data-model.md)
- [X] T005 Write `migrations/0084_contact_purpose_presence.sql` with only `ALTER TYPE contact_purpose ADD VALUE 'presence_request'` (a new value cannot be used in the transaction that adds it; pattern of `0062_client_kind_ios.sql`); in `migrations/0085_presence_requests.sql` add nullable `presence_request_id` on `family_contact_attempts`, and school setting `presence_escalation_minutes` (data-model.md `School settings.presence_escalation_minutes`; FR-027)
- [X] T006 [F] In the same migration register the foundation item type `presence_request` with its closing rule hook (005 FR-032) and SQL functions `presence_send`, `presence_answer`, `presence_remind`, `presence_link_call`, `presence_hand_over`, `presence_cancel`, `presence_close`, each revoked from `PUBLIC` and granted to `manbitna_app` (FR-043)
- [X] T007 [P] Add the new functions to `APP_CALLABLE_FUNCTIONS` (and its array length), the new tables to `TENANT_TABLES` and the demo lists in `tests/access/src/lib.rs` (shared, append; FR-043)
- [X] T008 Create `crates/db/src/presence/mod.rs` with typed rows and calls for the functions of T006, and register `pub mod presence;` in `crates/db/src/lib.rs` (shared, append)

### Domain

- [X] T009 [P] Create `crates/domain/src/presence.rs`: reasons, answer kinds, ETA values 15/30/60, state machine of data-model.md State transitions, `is_request_handler` (director, administrator; FR-005), escalation target resolution (owner, backup, else administrator then director; FR-027), adult exclusion (indicator or 18+ on the day in school timezone; FR-012); register in `crates/domain/src/lib.rs` (shared, append)
- [X] T010 [P] Unit tests for T009 in `crates/domain/src/presence.rs` (`#[cfg(test)]`): transitions, handler predicate, target fallback, 18th birthday on the day, missing date of birth

### Server, projections, seed, access scaffold

- [X] T011 Create `crates/app/src/presence/mod.rs` with the three read projections (handler, guardian, MCP without urgent reason; data-model.md Projections) and register the module in `crates/app/src/lib.rs` (shared, append); logs use `obs::Entry` fixed fields only, never a reason or note (FR-003)
- [X] T012 [P] Create `tests/access/tests/presence.rs` with school A/B fixtures (FR-034) and add `mod presence;` to `tests/access/tests/main.rs` (shared, append; FR-044)
- [X] T013 [P] Create `tools/seed/src/demo/presence.rs` (empty story builder), add `mod presence;` and the call at the end of `build()` in `tools/seed/src/demo/mod.rs`, bump `pub const VERSION` (shared, modify; FR-040)
- [X] T014 [P] Add `presence_request` link and purpose support to `crates/db/src/contact.rs` (`matches!` at the purpose check, carry `presence_request_id`; shared, modify; FR-024)

**Checkpoint**: schema, domain and scaffolds compile; `cargo test -p access-tests --test access -- presence::` runs.

## Phase 3: User Story 1 — Urgent request for one pupil (P1) 🎯 MVP

**Goal**: office sends an urgent request from the pupil page; guardian gets a reason-free push, answers; office tracks and hands over.
**Independent test**: quickstart steps 3 (without the clock) and 4.

### DB

- [X] T015 [F] [US1] Implement `presence_send` for urgent requests: reason required, note ≤ 280 (data-model.md `presence_requests.reason`, `presence_requests.note`), recipients via the per-pupil audience with the attendance-flag default (FR-006; 005 FR-029–FR-031), refuse a second open urgent request (FR-008), append `sent`, set `presence_requests.next_escalation_at`, write the `presence.urgent.sent` outbox row (037) in `migrations/0085_presence_requests.sql`
- [X] T016 [US1] Implement `presence_answer` for urgent kinds with the closed-request refusal under the row lock (data-model.md `presence_answers.kind`, `presence_answers.eta_min`, `presence_answers.other_name`, `presence_answers.other_relationship`, `presence_answers.source`; FR-013, FR-015) in `migrations/0085_presence_requests.sql`
- [X] T017 [US1] Implement `presence_hand_over` (data-model.md `presence_handovers.collector_kind`, `presence_handovers.collector_name`, `presence_handovers.collector_relationship`; FR-025) and `presence_link_call` (FR-024) in `migrations/0085_presence_requests.sql`

### Server/web

- [X] T018 [US1] Office compose modal (urgent tab, three preset reasons, note hint, recipients with 002 flags, escalation line, lock-screen and in-app previews) at `GET/POST /s/{slug}/{role}/students/{id}/presence…` in `crates/app/src/web/presence/compose.rs` and `crates/app/templates/presence/compose.html`; register routes in `crates/app/src/web/mod.rs` and `crates/app/src/web/office/mod.rs` (shared, append; FR-002, FR-006, FR-007, FR-038)
- [X] T019 [US1] Student record changes: band action «طلب حضور وليّ الأمر», per-row «اطلب الحضور» in a fixed end column, running-request banner with «ردود الأولياء» in `crates/app/src/web/students/record.rs`, `crates/app/templates/students/_tab_guardians.html`, `crates/app/templates/students/_guardian_rows.html` (shared, modify; FR-022)
- [X] T020 [US1] Tracking page with history, «سُلِّم» modal and call-sheet link (`purpose=presence_request`) in `crates/app/src/web/presence/tracking.rs` and `crates/app/templates/presence/tracking.html` (FR-021, FR-024, FR-025, FR-032)
- [X] T021 [F] [US1] Guardian web detail and answer (coming with ETA, someone else, call me, call the school) in `crates/app/src/web/presence/guardian.rs` and `crates/app/templates/presence/guardian_detail.html`; route in `crates/app/src/web/family.rs` (shared, modify; FR-013, FR-017, FR-037)
- [X] T022 [F] [US1] Register push event `presence.urgent.sent` (category «طلبات الحضور العاجلة», body of 037 FR-017, opaque reference) with the 037 outbox and its demo-mailbox path in `crates/app/src/presence/push.rs` (FR-028, FR-030, FR-041)

### API/MCP

- [X] T023 [US1] Endpoints `sendPresenceRequest`, `presenceRecipientPreview`, `getPresenceRequest`, `answerPresenceRequest`, `recordPresenceCall`, `handOverPresenceRequest` in `crates/app/src/api/presence.rs`; register in `crates/app/src/api/mod.rs` (shared, append); problem codes of the contract
- [X] T024 [P] [US1] MCP tools for list/read, send, call outcome, hand-over (state-changing) with urgent reason omitted in `crates/app/src/mcp/catalog.rs` and `crates/app/src/mcp/body_types.rs` (shared, append; FR-039)

### Android

- [X] T025 [P] [F] [US1] Guardian request detail, ETA chips, someone-else sheet, call-school action in `android/app/src/main/java/com/manbitna/app/presence/GuardianRequestScreen.kt` and `SomeoneElseSheet.kt`; add `SchoolPage` entries in `home/SchoolNavigation.kt` and routes in `home/RoleShell.kt` (shared, append)
- [X] T026 [P] [US1] Office compose (urgent) and tracking with «سُلِّم» in `android/app/src/main/java/com/manbitna/app/presence/OfficeComposeScreen.kt` and `OfficeTrackingScreen.kt`
- [X] T027 [P] [F] [US1] Deep link `/presence/{rid}` in `android/app/src/main/java/com/manbitna/app/inbox/InboxLink.kt` and `android/app/src/main/AndroidManifest.xml` (shared, append; 037 FR-021)

### iOS

- [X] T028 [P] [F] [US1] Guardian request detail, ETA chips, someone-else sheet, call-school action in `ios/Manbitna/Pages/Presence/GuardianRequestView.swift` and `SomeoneElseSheet.swift`; `SchoolPage` cases in `ios/Manbitna/Navigation/SchoolNavigation.swift` and `ios/Manbitna/Home/SchoolPageRouter.swift` (shared, append)
- [X] T029 [P] [US1] Office compose (urgent) and tracking with «سُلِّم» in `ios/Manbitna/Pages/Presence/OfficeComposeView.swift` and `OfficeTrackingView.swift`
- [X] T030 [P] [F] [US1] `LinkRoute` case for `/presence/{rid}` in `ios/Manbitna/App/LinkRouter.swift` and `ios/Manbitna/App/NotificationRouter.swift` (shared, append)

### Tests

- [X] T031 [US1] Access tests in `tests/access/tests/presence.rs`: teacher and finance officer cannot send and see no request or reason; unrelated guardian 404; ended link loses access; other school; second urgent refused; answer after hand-over refused; history entries with actor; the someone-else and collector fields visible only to request handlers and the pupil's recipient guardians (FR-035) (SC-006, SC-007)
- [X] T032 [P] [US1] Log-privacy marker test (pupil name, note, reason never logged) in `crates/app/tests/log_privacy.rs` (shared, append; SC-005)
- [X] T033 [P] [US1] Demo-mailbox test: urgent push lands in the visitor mailbox, nothing external, body has no name or reason, in `crates/app/tests/demo_mailbox.rs` (shared, append; FR-041)

**Checkpoint**: US1 demoable on web, Android and iPhone.

## Phase 4: User Story 2 — Group request from a cancelled session (P1)

**Goal**: the 004 cancel confirmation asks the group's guardians to come, with exclusions and waiting place.
**Independent test**: quickstart step 1 and 5.

### DB

- [X] T034 [F] [US2] Group confirm function `presence_group_confirm`: inside the existing cancel transaction create the group (data-model.md `presence_request_groups.waiting_place`, `presence_request_groups.excluded`), compute exclusions (other session later that day, adult-learner indicator, 18+ on the day; FR-012), create per-pupil requests set-based and their outbox rows in one call (R7, FR-045); preview function `presence_group_preview` in `migrations/0085_presence_requests.sql`

### Server/web

- [X] T035 [US2] Cancel confirmation option block (ticked, counts, exclusions with cause, waiting place, guardian text preview with the «مكتب الإدارة» default; hidden for non-handlers) in `crates/app/src/web/office/attendance/cover.rs` and `crates/app/templates/attendance/office/cover_cancel_confirm.html` (shared, modify; FR-009, FR-010, FR-011)
- [X] T036 [US2] Group tracking page with counts and rows by what needs action, and the print page (no reason, appends `printed`) in `crates/app/src/web/presence/group.rs`, `crates/app/templates/presence/group.html`, `crates/app/templates/presence/print.html` (FR-021, FR-025)
- [X] T037 [US2] «حصص اليوم»: urgent strip, rail badge, cancelled row with one «ردود الأولياء n/m» link, one line per row, in `crates/app/src/web/office/today.rs` and `crates/app/templates/office/today.html` (shared, modify; FR-022, FR-023)

### API/MCP

- [X] T038 [US2] `presenceGroupPreview`, `getPresenceGroup`, `listPresenceRequests`, and the `CoverCancelPresence` member on the 004 cancel body in `crates/app/src/api/presence.rs` and `crates/app/src/api/cover.rs` (shared, modify)

### Android

- [X] T039 [P] [US2] Cancel confirmation option and group tracking in `android/app/src/main/java/com/manbitna/app/presence/GroupTrackingScreen.kt`, `android/app/src/main/java/com/manbitna/app/cover/CoverScreens.kt` and `CoverViewModels.kt` (shared, modify)

### iOS

- [X] T040 [P] [US2] Cancel confirmation option and group tracking in `ios/Manbitna/Pages/Presence/GroupTrackingView.swift`, `ios/Manbitna/Pages/AbsenceCover/CoverPageViews.swift`, `AbsenceCoverModels.swift` and `AbsenceCoverService.swift` (shared, modify)

### Tests

- [X] T041 [US2] Access and behaviour tests in `tests/access/tests/presence.rs`: unticked option sends nothing; exclusions by cause; waiting place default «مكتب الإدارة»; cover coordinator without office role sees no option; print has no reason and is recorded
- [X] T042 [P] [US2] Budget test: a 40-pupil confirm is one DB round trip from the handler, in `tests/access/tests/presence.rs` (FR-045)

## Phase 5: User Story 3 — Escalation to a call (P1)

**Goal**: unanswered or «اتصلوا بي» urgent requests alert the follow-up owner, then the backup.
**Independent test**: quickstart step 3 with the clock advanced.

### DB

- [X] T043 [F] [US3] Escalation functions in `migrations/0085_presence_requests.sql`: `presence_escalate_check(request_id, level)` re-reads the request (data-model.md `presence_requests.next_escalation_at`, `presence_requests.escalation_level`), appends an idempotent `escalated` event, resolves the target of FR-027, writes the `presence.urgent.escalated` outbox row and returns the next level and delay; `presence_escalate_overdue(now)` for the backstop; immediate escalation on `call_me` inside `presence_answer`
- [X] T044 [US3] Delayed queue message: add `EventsJobs::send_delayed` and `PresenceEscalateCheck {school_id, request_id, level}` in `crates/app/src/jobs.rs` (shared, append); send it after the urgent-send commit with the school's delay; implement the producer and the consumer arm (enter the school context, call `presence_escalate_check`, enqueue the next level) in `crates/worker/src/events.rs` (shared, modify; R6)
- [X] T045 [P] [US3] Backstop job `presence.escalate_backstop` on `Cadence::EveryTick` (lists schools like `outbox_sweep`, escalates requests overdue by more than two minutes) in `crates/worker/src/schedule.rs` (shared, append); honour `delay_seconds` locally in `crates/devserver/src/main.rs` only if the local queue ignores it (shared, modify)
- [X] T046 [F] [US3] Register card types `presence_escalated` and `presence_urgent` (no reason; FR-046) with the «يحتاج انتباهك» registry and push event `presence.urgent.escalated` in `crates/app/src/presence/cards.rs` and `crates/app/src/presence/push.rs`
- [X] T047 [US3] «لم يصله إشعار» rows with a call button from the start for recipients without an active device (FR-007) in `crates/app/src/web/presence/tracking.rs`

### Android / iOS

- [X] T048 [P] [F] [US3] Office card actions (call sheet, or «ردود الأولياء» without contact permission) in `android/app/src/main/java/com/manbitna/app/presence/PresenceCards.kt`
- [X] T049 [P] [F] [US3] Same card actions in `ios/Manbitna/Pages/Presence/PresenceCards.swift`

### Tests

- [X] T050 [US3] Tests in `tests/access/tests/presence.rs`: escalation after the delay, backup after a second delay, «اتصلوا بي» immediate, non-office owner replaced by administrator then director, sweep idempotent on replay, no number or call action without `contact_visibility`, escalation push body generic; alert within one minute of the delay (SC-003)

## Phase 6: User Story 4 — Guardian finds and answers requests (P2)

**Goal**: Home card while open, «طلبات المدرسة» on the child's page, never «الرسائل»; co-guardians see each other's answer.
**Independent test**: as لينا on both apps, open from push, Home card and child page; nothing in «الرسائل».

- [X] T051 [F] [US4] Guardian Home card and child-page row partials for item type `presence_request` (urgent first; stays until hand-over or cancel) in `crates/app/templates/presence/_guardian_card.html` and `_child_row.html`, wired through the foundation's renderer (FR-018, FR-019)
- [X] T052 [US4] Co-guardian answers in the guardian projection (name, current answer, ETA; never numbers) in `crates/app/src/presence/mod.rs` (FR-016)
- [X] T053 [P] [F] [US4] Android Home card and child-page section for `presence_request` in `android/app/src/main/java/com/manbitna/app/presence/GuardianCards.kt` (and `family/ChildProfileScreen.kt` only if the foundation does not render item rows; shared, modify)
- [X] T054 [P] [F] [US4] iOS Home card and child-page section in `ios/Manbitna/Pages/Presence/GuardianCards.swift` (and `Pages/Family/FamilyProfileViews.swift` only if needed; shared, modify)
- [X] T055 [P] [F] [US4] Android quick-reply actions (unlock required on API 31+, none below) on `presence.urgent.sent` in `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt` (shared, modify; FR-031)
- [X] T056 [P] [F] [US4] iOS notification category with authentication-required «أنا قادم/ة» and «اتصلوا بي» actions in `ios/Manbitna/App/NotificationRouter.swift` (shared, modify; FR-031)
- [X] T057 [US4] Tests in `tests/access/tests/presence.rs`: request never in «الرسائل» list or count; child page lists only that child's requests; co-guardian sees answer, other pupils' guardians see nothing; lock-screen answer stored with no ETA

## Phase 7: User Story 5 — Non-urgent request with slots (P2)

**Goal**: meeting invitation with slots and reply-by; no escalation; follow-up card after reply-by.
**Independent test**: quickstart step 7.

- [X] T058 [F] [US5] Non-urgent branch of `presence_send` (data-model.md `presence_requests.subject`, `presence_requests.message`, `presence_requests.slot_policy`, `presence_requests.reply_by`, `presence_request_slots.starts_at`, `presence_request_slots.duration_min`; first-priority default), slot and propose answers (data-model.md `presence_answers.slot_id`, `presence_answers.proposed_at`), `presence_close`, outbox `presence.non_urgent.sent` in `migrations/0085_presence_requests.sql` (FR-004, FR-014)
- [X] T059 [US5] Non-urgent tab of the compose modal and slot picker in `crates/app/src/web/presence/compose.rs` and `crates/app/templates/presence/compose.html`; guardian slot choice and private-reply link (005 FR-013) in `crates/app/templates/presence/guardian_detail.html`
- [X] T060 [F] [US5] Card type `presence_follow_up` after reply-by (FR-046) in `crates/app/src/presence/cards.rs`; endpoint `closePresenceRequest` in `crates/app/src/api/presence.rs`
- [X] T061 [P] [US5] Android non-urgent compose and slot choice in `android/app/src/main/java/com/manbitna/app/presence/OfficeComposeScreen.kt` and `GuardianRequestScreen.kt`
- [X] T062 [P] [US5] iOS non-urgent compose and slot choice in `ios/Manbitna/Pages/Presence/OfficeComposeView.swift` and `GuardianRequestView.swift`
- [X] T063 [US5] Tests in `tests/access/tests/presence.rs`: no escalation for non-urgent; follow-up card appears after reply-by; optional-category preference honoured; up to five slots

## Phase 8: User Story 6 — Office on the phone (P2)

**Goal**: office Home shows the escalated card first and a group progress card; tracking with calls and «سُلِّم».
**Independent test**: as سمير on both apps, open from the escalation push, call, record outcome and hand-over.

- [X] T064 [P] [F] [US6] Android office Home cards via the foundation block, tracking, call outcome and «سُلِّم» in `android/app/src/main/java/com/manbitna/app/presence/OfficeTrackingScreen.kt` and `PresenceCards.kt`
- [X] T065 [P] [F] [US6] iOS same in `ios/Manbitna/Pages/Presence/OfficeTrackingView.swift` and `PresenceCards.swift`
- [X] T066 [US6] Add the presence pages to `ANDROID_PAGES` and `IOS_PAGES` in `tools/tokens/src/parity.rs` and block rows in `specs/017-ios-app/contracts/parity.md` (shared, append); `cargo run -p tokens -- parity` passes (FR-037)

## Phase 9: Polish and cross-cutting

- [X] T067 Cancel and close flow: `presence_cancel` with reason, `presence_close` for settled non-urgent requests (FR-026), `presence.urgent.cancelled` push, guardian «أُلغي الطلب», MCP cancel tool marked destructive, in `migrations/0085_presence_requests.sql`, `crates/app/src/web/presence/tracking.rs`, `crates/app/src/api/presence.rs`, `crates/app/src/mcp/catalog.rs` (FR-026, FR-039)
- [X] T068 Retention job `presence.retention` (medical code → `urgent_reason_removed` after the confirmed period, event appended; data-model.md `presence_requests.reason`) as a Daily job in `crates/worker/src/schedule.rs` (shared, append), period constant gated on G2 (R4)
- [X] T069 Demo story (group request with mixed answers, escalated urgent, non-urgent with slots, closed past request) in `tools/seed/src/demo/presence.rs`; `tests/access/tests/demo_template.rs` passes (FR-040)
- [X] T070 [P] MCP tests: tool list, annotations (cancel destructive), urgent reason absent, demo routes to mailbox, in `crates/app/tests/mcp.rs` (shared, append; FR-039)
- [X] T071 [P] Second fixture school test with a 5-minute delay and different palette in `tests/access/tests/presence.rs` (SC-008)
- [X] T072 [P] RTL rendering snapshot tests for compose, tracking and guardian detail: Android Paparazzi in `android/app/src/test/java/com/manbitna/app/presence/PresenceSnapshotTest.kt` (images in `android/app/src/test/snapshots/`), iOS in `ios/ManbitnaTests/Presence/PresenceRTLTests.swift`
- [X] T073 Run [quickstart.md](quickstart.md) end to end on the devserver, time SC-001 (send < 30 s), SC-002 (one extra confirmation) and SC-004 (two taps), and record results in `specs/038-guardian-presence-request/checklists/implementation.md`
- [X] T074 Record the open gates G1 (Arabic review), G2 (retention), G3 (devices), G4 (staging CPU) with owner and status in `specs/038-guardian-presence-request/checklists/implementation.md`

## Phase 10: Cancel a session from anywhere (US7 to US9, amendment 2026-12-22)

**Goal**: one confirmation reached from every place that shows a session, for the direction and for a
session's own teacher; families told once.

**Independent test**: quickstart.md, "Cancelling a session from anywhere".

### DB and domain

- [X] T075 [US7] Migration (number at merge): table `session_cancellations` with RLS and insert-only grants (data-model.md), `session_cancelled` in the `presence_requests.reason` check, outbox kind `session_cancel.notify`; add the table to `TENANT_TABLES` and the demo lists in `tests/access/src/lib.rs`
- [X] T076 [P] [US7] `crates/domain/src/session_cancel.rs`: who may cancel or restore (FR-048, FR-049, FR-059), what is offered and ticked (FR-053, FR-055), reason rules (FR-050), with unit tests at 60 and 61 minutes, at the start and at the end time
- [X] T077 [US7] `crates/db/src/session_cancel.rs`: facts, preview, `cancel` over the three existing paths (R14), `restore`, repeat-safe by `cancellationId`, refused when the revision changed (FR-060 to FR-062)
- [X] T078 [US7] `group_send` in `crates/db/src/presence/mod.rs` takes the reason (FR-054) and accepts a session already cancelled, once per cancellation (FR-057)

### Server and web

- [X] T079 [US7] Confirmation page, restore and call-guardians routes in `crates/app/src/web/session_cancel.rs` and `crates/app/templates/schedule/cancel_confirm.html`, with strings in the three `locales/*.ftl`; the cover desk's cancel button opens it (FR-047, FR-050, FR-053, FR-055)
- [X] T080 [US7] Direction entry points: today and office home rows, session search, week pages with the block menu, dated session page with its "why not" line, extra sessions; the change form links to the confirmation (FR-052, FR-057)
- [X] T081 [US7] Weekly slot of a published timetable: choice of date, then the confirmation (FR-051)
- [X] T082 [US8] Teacher entry points: «جدولي», Home and the dated session page, with the "office will be alerted" line (FR-049, FR-058)
- [X] T083 [US8] Staff pushes and the card `session_cancelled_by_teacher` in `crates/app/src/presence/cards.rs` (FR-058; contracts/push-and-cards.md)
- [X] T084 [US9] Families' notice and restoration follow-up from the queue in `crates/app/src/inbox/session_cancel.rs`, leaving out guardians who received the group request (FR-055, FR-056, FR-059)
- [X] T085 [US7] Spotlight: `cancel-lesson` for teachers, on groups and staff, opening the confirmation, in `crates/app/src/spotlight.rs`, with the shared fixtures of 044 (FR-052)

### API and MCP

- [X] T086 [US7] The four operations of contracts/openapi.yaml in `crates/app/src/api/session_cancel.rs`; `reason` omitted for `session_cancelled` (R18)
- [X] T087 [P] [US7] MCP tools preview (read-only), cancel (destructive), restore and call the guardians (state-changing) in `crates/app/src/mcp/catalog.rs` (FR-063)

### Phones (same change)

- [X] T088 [P] [US7] Android: confirmation sheet and entry points in `android/app/src/main/java/com/manbitna/app/sessioncancel/`, the schedule, today, register and search screens, for both roles; RTL snapshots
- [X] T089 [P] [US7] iPhone: the same in `ios/Manbitna/Pages/SessionCancel/` and the matching screens; regenerate the client from the contract
- [X] T090 [US7] Parity rows in `tools/tokens/src/parity.rs` and `specs/017-ios-app/contracts/parity.md`

### Seed, tests and checks

- [X] T091 [US8] Demo data: a session cancelled by a teacher with its card and notice, in `tools/seed/src/demo/` (FR-064)
- [X] T092 [US7] Access tests in `tests/access/tests/session_cancel.rs`, with `mod session_cancel;` in `tests/access/tests/main.rs`: every refusal of FR-064, two confirms, a changed session, cover desk agreement (FR-060)
- [X] T093 [US9] Family tests: no guardian told twice, request or notice but not both, a sibling left out of the request, no staff reason in any family message, all in the demo mailbox (SC-011)
- [X] T094 [US7] Web tests: each entry point present for who may cancel and absent for others; script and CSS budgets hold with no new script
- [ ] T095 Run the quickstart section on web and both phones, count taps (SC-009), and record results and the Arabic review of new strings (G1) in `checklists/implementation.md`

## Amendment 2026-12-29: calls, hand-overs and unreachable guardians (FR-065)

- [x] T172-3 `noGuardian` state, its label, the family tab link and the confirmation count, in `crates/db/src/presence/` and `crates/app/src/{presence,web/presence}/`; tests `presence.rs`, `presence_web.rs`
- [x] T172-4 Call and hand-over on the web group rows, returning to the group; the status text wraps
- [x] T172-5 Reminder counts on the web, API and MCP
- [x] T172-6 [P] Android and iPhone: the new state, the row actions, the reminder words and «أُرسل الطلب.» after a send

## Dependencies

- Phase 10: T075 and T076 → T077 → T078 → T079 → T080 to T085. T086 needs T077 and T078, and blocks T087 to
  T089. T092 to T094 follow the code they test. T094 needs the script budget failure in CI fixed first.

- Foundation (005, 037, 027/033) → every `[F]` task.
- Phase 1 → Phase 2 → stories. T004–T006 (migration) block all DB tasks; T008, T011 block server tasks;
  T023 (API) blocks Android and iOS screens of every story.
- US1 → US2 (reuses tracking), US3 (escalates urgent requests), US4 (guardian surfaces). US5 and US6
  depend only on Phase 2 and the US1 API.
- T067 needs US1; T069 needs every story's data.

## Parallel examples

- After T023: T025–T027 (Android) ‖ T028–T030 (iOS) ‖ T024 (MCP) ‖ T032–T033 (tests).
- US2: T039 ‖ T040 once T038 is done.
- US3: T045 ‖ T046 after T044; T048 ‖ T049.
- US4: T053 ‖ T054 ‖ T055 ‖ T056.

## Implementation strategy

1. MVP: Phases 1–3 (urgent request for one pupil on web and both apps).
2. Add US2 and US3 (group request and escalation): the full urgent path the founder approved.
3. Add US4–US6, then polish. Each story is demoable on its own.
4. Not verifiable locally: G1 Arabic copy, G2 retention, G3 physical devices, G4 staging CPU.
