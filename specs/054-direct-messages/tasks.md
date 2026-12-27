# Tasks: 054 direct messages and findable conversations

**Input**: [spec](spec.md), [plan](plan.md), [research](research.md), [data model](data-model.md), [contracts](contracts/http.md), [quickstart](quickstart.md)

## Phase 1: Setup

Contracts and earlier specs first.

- [X] T001 Note the amendments in `specs/005-school-inbox/spec.md` (FR-013, FR-014), `specs/031-school-conversations/spec.md` (FR-004, FR-012, FR-013) and `specs/033-mobile-school-hub/spec.md` (FR-015, FR-016), each pointing to 054
- [X] T002 Add to `specs/031-school-conversations/contracts/openapi.yaml` the routes of `specs/054-direct-messages/contracts/http.md`; keep `direct` out of the enum returned by `GET /conversations` and define the new item types for `/messages`
- [X] T003 Add the Arabic, English and French strings for direct messages, the list, the create dialog, reports and review to `locales/ar.ftl`, `locales/en.ftl`, `locales/fr.ftl` and run `cargo run -p i18n-export`

## Phase 2: Foundational

Blocks every story.

- [X] T004 Migration `migrations/0118_direct_conversations.sql` (next free number): `conversations.kind`, `conversations.direct_low`, `conversations.direct_high`, `conversations.name`, `conversations.moderator_membership_id`, their checks, unique index, and table `conversation_reviews` (`conversation_reviews.reason`, `conversation_reviews.up_to_post_pos`), per `specs/054-direct-messages/data-model.md`
- [X] T005 [P] `may_message` and `ConversationKind::Direct` with unit tests in `crates/domain/src/conversations.rs`, per the Rules table of `data-model.md` (never students, never oneself)
- [X] T006 Add the `direct` eligibility branch to `crates/db/src/conversations/live_eligible.sql` and `access.rs`: participant only, guardian needs a current verified link, `can_moderate` and `is_publisher` false, no member window, history floor 0, moderator optional, no moderator union in `eligible_membership_ids`, `enforce_active_moderator` skipped
- [X] T007 Change every `kind = 'notice_discussion' THEN 0` history-floor condition to `kind <> 'group_room'` in `crates/db/src/conversations/rooms.rs` and `search.rs` (research R2)

**Checkpoint**: `cargo test -p domain may_message` passes; existing `conversations::` access tests still pass.

## Phase 3: User Story 1, write to a colleague or guardian (P1) 🎯 MVP

**Goal**: open a conversation with a person, exchange messages, be alerted. **Independent test**: director, teacher and finance officer each write to a colleague and a guardian; replies arrive; a third person sees nothing.

- [X] T008 [US1] Access tests in `tests/access/tests/direct_messages.rs`: third person, director not participant, other school, teacher and unrelated guardian, ended assignment (read yes, send no), expired substitute (cover ended), ended guardian link, guardian of a sibling under another payer (teacher of one child only reaches that child's guardians), unrelated child, chat and discussions both off (open, send, list still work, FR-012), student, same pair opened twice and concurrently, empty conversation hidden from recipient, several posts all visible to a recipient, two roles of one person
- [X] T009 [US1] `open_direct`, recipient query (Arabic-tolerant name search with `arabic::normalise`, `joined`, phone only when the viewer may see it) and send check through `may_message` in new `crates/db/src/conversations/direct.rs`
- [X] T010 [US1] Serve `direct` in `crates/db/src/conversations/posts.rs`: messages and quotes only, no polls or votes, no opt-in flag required, `peer` in the summary
- [X] T011 [US1] `POST /conversations/direct` and `GET /messages/recipients` in `crates/app/src/api/conversations.rs`, excluding `direct` from the existing `GET /conversations`
- [X] T012 [US1] Web open and send in `crates/app/src/web/conversations.rs` and `crates/app/templates/conversations/workspace.html`: privacy banner, not-joined dialog with call, read-only state, and a recipient picker (search, people by section) behind a «رسالة جديدة» button that US4 later extends
- [X] T013 [P] [US1] Direct posts take the `private_messages` category in `crates/db/src/inbox/feature_scope.sql`; test recipients, preference and generic text in `tests/access/tests/direct_messages.rs`
- [X] T014 [P] [US1] Android: recipient picker, open and chat with banner, not-joined and read-only states in `android/app/src/main/java/com/manbitna/app/conversations/` and `android/app/src/main/java/com/manbitna/app/api/ConversationsApi.kt`
- [X] T015 [P] [US1] iPhone: the same screens with the same names in `ios/Manbitna/Pages/Conversations/`
- [X] T016 [P] [US1] Fictional direct conversations (staff to staff, teacher to guardian, one reported) and one `conversation_reviews` row, so `demo_template::` passes, in `tools/seed/src/demo/conversations.rs`; cover them in `crates/app/tests/demo_mailbox.rs`
- [X] T017 [US1] Page and API tests in `crates/app/tests/conversations.rs`: open, send, retry appears once, refusal is 404

**Checkpoint**: Story usable on its own from the new-message recipient list.

## Phase 4: User Story 1, reports and reviewed access

Ships to production together with Phase 3 (FR-008, FR-009).

- [X] T018 [US1] Access tests in `tests/access/tests/direct_messages.rs`: review needs a reason and a report, director or administrator only and never a participant, five minutes, shows posts before the review only, both participants see it, audited; report list and closing limited to the same two roles
- [X] T019 [US1] Report list for director and administrators, closing a report (reviewed, dismissed) and `review` in `crates/db/src/conversations/direct.rs`, event listed in `audit_trail.rs`
- [X] T020 [US1] `GET /conversations/reports`, `POST /conversations/reports/{reportId}` and `POST /conversations/{id}/review` in `crates/app/src/api/conversations.rs` and `web/conversations.rs`, with the report action and the review notice in `templates/conversations/workspace.html`
- [X] T021 [P] [US1] Report action, review notice and office report list with closing in `android/app/src/main/java/com/manbitna/app/conversations/`
- [X] T022 [P] [US1] The same in `ios/Manbitna/Pages/Conversations/`

## Phase 5: User Story 2, find a conversation (P1)

**Goal**: one list with kind switch, filters and search. **Independent test**: find a private message, a group and a discussion on each platform.

- [X] T023 [US2] Tests in `tests/access/tests/conversations.rs` and `crates/app/tests/conversations.rs`: merged order, paging by time, each kind and filter, search sections, nothing unreadable returned, Messages count adds unread announcements and conversations and skips muted ones (FR-020)
- [X] T024 [US2] Merged list and search in new `crates/db/src/conversations/messages.rs` using `crates/db/src/inbox/threads.rs`; one query for conversation rows, no member resolution per row (research R6); register it in `conversations/mod.rs`
- [X] T025 [US2] `GET /messages` and `GET /messages/search` in `crates/app/src/api/conversations.rs`
- [X] T026 [US2] Web list, kind switch, filter menu (icon tile, label, chevron), three-section search and centred unread counts in `templates/conversations/workspace.html`, `static/css/conversations.css`, `static/js/conversations.js`
- [X] T027 [US2] Point «الرسائل» at the one list, drop the chat segment and keep announcements and suggestions tabs in `crates/app/src/places.rs`, `nav.rs`, `web/inbox/threads.rs`; keep the page reachable when both chat settings are off (FR-012), count per FR-020; update `crates/app/tests/navigation_us1.rs`
- [X] T028 [P] [US2] Android list in `android/app/src/main/java/com/manbitna/app/conversations/ConversationsScreen.kt`, `home/MessagesSegments.kt`, `inbox/InboxScreen.kt`, `inbox/OfficeThreadsScreen.kt`
- [X] T029 [P] [US2] iPhone list in `ios/Manbitna/Pages/Conversations/ConversationsViews.swift`, `ios/Manbitna/Pages/Inbox/InboxPages.swift`, `ios/Manbitna/Navigation/`

## Phase 6: User Story 3, message from wherever the person is (P2)

**Goal**: «مراسلة» on every place a person appears, «الملف» back. **Independent test**: each entry point of FR-014 reaches the conversation in one action.

- [X] T030 [US3] Page tests in `crates/app/tests/conversations.rs`: action present where allowed, absent where not, «الملف» only when the viewer may see the page
- [X] T031 [US3] Web «مراسلة» on `templates/office/staff_detail.html`, the staff directory rows, `templates/students/_tab_guardians.html`, `guardian_record.html`, the guardian directory, `templates/office/group.html`, the people directory, `templates/attendance/office/call_sheet.html`, `students/_call_sheet.html`, `templates/activities/show.html`, `templates/finance/payer.html`; «الملف» in the conversation header
- [X] T032 [US3] «مراسلة» in search results and actions in `crates/app/src/spotlight.rs`
- [X] T033 [P] [US3] Android: the same entry points in `android/app/src/main/java/com/manbitna/app/staff/StaffScreens.kt`, `guardians/GuardianRecordScreen.kt`, `students/StudentRecordScreen.kt`, `students/CallSheet.kt`, `groups/`, `admin/people/PeopleScreen.kt`, `home/SearchScreen.kt`, `home/ActivitiesScreen.kt`, `home/FinanceScreens.kt`
- [X] T034 [P] [US3] iPhone: the same entry points in `ios/Manbitna/Pages/Staff/`, `ios/Manbitna/Pages/Student/`, `ios/Manbitna/Pages/Directories/`, `ios/Manbitna/Pages/Search/`, `ios/Manbitna/Pages/Activities/`, `ios/Manbitna/Pages/Tuition/`, `ios/Manbitna/Pages/OfficeAttendance/`

## Phase 7: User Story 4, create from one button (P2)

**Goal**: «رسالة جديدة» creates message, group, announcement, official discussion. **Independent test**: director creates each on web and phone; finance officer is offered none of the three.

- [X] T035 [US4] Tests in `crates/app/tests/conversations.rs`: rows offered per role, discussions-off state, overlapping audiences counted once
- [X] T036 [US4] Extend the US1 picker into the create dialog, one list (a guardian's button stays the office enquiry, FR-023), in `templates/conversations/workspace.html` and `static/js/conversations.js`
- [X] T037 [US4] Web group audience picker (all staff parent with names, teachers only, class guardians, class teachers, chips, count) replacing the long radio list, using the existing preview route
- [X] T038 [US4] Announcement and official discussion switch at the top of `templates/inbox/compose.html` and `web/inbox.rs`, unavailable with a settings link when discussions are off
- [X] T039 [P] [US4] Android create sheet, picker parent selection and composer switch in `android/app/src/main/java/com/manbitna/app/conversations/AudiencePicker.kt`, `ConversationsScreen.kt`, `inbox/ComposeNoticeScreen.kt`
- [X] T040 [P] [US4] iPhone: the same in `ios/Manbitna/Pages/Conversations/AudiencePicker.swift`, `ConversationsViews.swift`, `ios/Manbitna/Pages/Inbox/ComposeViews.swift`

## Final Phase: polish and cross-cutting

- [X] T041 Director agent tools (list messages, get, send, open) in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`; no review tool (FR-027)
- [X] T042 [P] Update `specs/017-ios-app/contracts/parity.md`, run `cargo run -p tokens -- parity` and the Android and iPhone conversation tests
- [X] T043 [P] Extend `tests/e2e/conversations.spec.ts` with open, reply, find
- [X] T044 Check the screens against `design/mockups/054-direct-messages/` and `DESIGN.md` on web, Android and iPhone with demo data
- [X] T045 Run `specs/054-direct-messages/quickstart.md`, including `request_context::`, `demo_template::`, `tenant_isolation::`; set the status in `specs/README.md`

## Dependencies

- Setup, then Foundational, then the stories.
- US1 first. Phases 3 and 4 reach production together.
- US2 needs US1's `peer` summary. US3 needs only `POST /conversations/direct`. US4 needs the list from US2.
- Android and iPhone tasks need the contract (T002) and the API task of the same phase.

## Parallel work

Within a phase, the Android, iPhone and demo tasks marked [P] touch separate directories and can run side by side once that phase's API is in. US3 can run alongside US2 except for the shared Android search screen.

## Delivery

MVP is US1 (Phases 1 to 4). Then US2, US3, US4, each as its own pull request.
