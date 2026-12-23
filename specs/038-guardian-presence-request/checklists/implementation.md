# 038 implementation notes

## Foundation contracts 038 uses (T001, 2026-12-20)

- Child-specific item: `domain::inbox::ChildItem` through `db::inbox::create_draft` (selection
  `Selection::Pupils`), `choose_guardian`, `preview`, `publish` (crates/db/src/inbox/audience.rs). Item type
  `presence_request`; one notice per pupil; `inbox_child_items` row per copy; closing with
  `close_child_item` semantics (closed once, guard trigger `inbox_child_items_closed_once`).
- Guardian Home cards and child page: `db::inbox::child_items` / `GET /api/v1/m/{m}/inbox/child-items`
  (foundation contract B). Push link: `GET /api/v1/inbox/links/{locator}` returns
  `childItem.itemType = "presence_request"` (contract A).
- Categories and events: `domain::notifications::Event::{UrgentRequestSent, UrgentRequestReminded,
  UrgentRequestEscalated, UrgentRequestCancelled, RequestSent, RequestReminded}`; categories
  `urgent_presence_requests` (mandatory) and `school_notices`. Wording keys `push-urgent-request`,
  `push-urgent-escalation`, `push-urgent-cancelled`, `push-neutral`.
- Office cards: `crates/app/src/homes.rs` `AttentionProvider` registered in `AttentionProviders`
  (contract C); 038 card kinds `presence_urgent`, `presence_escalated`, `presence_follow_up`.

## Decisions taken while building (not founder decisions)

1. **JSON is camelCase**, like 005 and the foundation endpoints; the 038 contract was rewritten from
   snake_case before any client code (openapi 0.2.0). The 004 cancel body member stays snake_case like
   the rest of that body.
2. **Request id = the child item's `noticeId`.** The foundation's Home card, child-page row and push link
   all carry `noticeId`, so they open the presence detail without another lookup.
3. **Writes are SQL statements in `crates/db/src/presence/`** (the house pattern of 005, which 038 builds
   on), not new `app.*` PL/pgSQL functions. Constitution IV is kept by grants (history tables:
   `SELECT, INSERT` only) and a guard trigger on `presence_requests` that allows only the state
   transitions of data-model.md and the retention rewrite. No new `app.*` function is callable by the
   app, so `APP_CALLABLE_FUNCTIONS` gains no entry (FR-043 holds trivially); the trigger function is
   revoked from `PUBLIC`.
4. **Every presence push goes through 005's reminder intents.** Sent: the publication intent of the
   item (event `urgent_request_sent` / `request_sent`). Reminder, cancellation and escalation: an
   `inbox_reminders` row with targets and an intent `kind = 'reminder'` naming its own event and
   category. Escalation goes to staff through the foundation's staff alert carrier (item 10). No change
   to the dispatch SQL or the worker transports.
5. **Escalation**: at send the server enqueues two delayed `Work::PresenceEscalate` messages
   (level 1 after the school's delay, level 2 after twice the delay); each re-reads the request and does
   nothing if it is answered, called or closed. «اتصلوا بي» escalates in the answer transaction. The
   tick job `presence.escalate_backstop` catches lost messages (overdue by more than two minutes).
6. **Calls**: the 004 call sheet with `purpose = presence_request` and `presence_request_id` on the
   attempt; the attempt is the link (no separate `/calls` endpoint). A logged call stops escalation.
7. **Push payload** gains `event`; APNs `aps.category = PRESENCE_URGENT` for urgent sent and reminder
   pushes only, so quick replies never show on escalation or cancellation pushes.
8. **Migrations** `0087_contact_purpose_presence.sql` (enum value only) and
   `0088_presence_requests.sql` (orchestrator numbering; plan said 0084/0085).
9. **Group confirm cost**: a fixed number of statements whatever the group size (draft, preview,
   publish, request rows, cancel), not literally one round trip; every per-pupil row is set-based.

10. **Staff alert carrier.** Escalation (timed, backup and «اتصلوا بي») calls the foundation's carrier:
    `db::staff_alerts::enqueue_system_staff_alert(tx, &[target], Event::UrgentRequestEscalated,
    StaffAlertTarget { route: "presence_request", id: request })`, announced with `delivery::announce_staff`.
    The carrier gained a system entry point (escalation runs as a job, with no acting membership) and
    `staff_alerts.actor_id` became nullable for system alerts; the same two changes were sent to the
    coordinator to mirror in `manbitna-local`. Route `presence_request` is registered on the web
    (`STAFF_ALERT_ROUTES`) and in both apps' route registries.
11. **Escalation delay setting** lives on `inbox_settings.presence_escalation_minutes` (5–30, default 10). No
    settings screen edits it yet (not in tasks.md); the seed and tests set it directly.
12. **Contract fixes by the iPhone worker** (generator limits, wire format unchanged): `AnswerInput.etaMin` enum
    moved to the description (the server checks 15/30/60), and nullable `oneOf` members became optional `$ref`s.

## Results (T073, 2026-12-20, demo devserver on port 8791, over HTTP)

The Browser pane could not render (session not on screen), so the walkthrough ran as HTTP requests with a
demo session cookie; screens were checked by their markers.

- Director home: «يحتاج انتباهك» shows the escalated card first (action `presence_call`, «اتصال») and the
  group card «حصة … الملغاة · ردود الأولياء 5/8»; «حصص اليوم» shows the urgent strip with the same count.
- **SC-001**: compose page + send of an urgent request (medical reason) from the pupil's record took 0.7 s of
  server time (send alone 0.11 s); one form with the reason preselected by one tap is well under 30 s.
  Tracking showed the reason to the director, the not-reached row with its call link, and the history.
- **SC-002**: the group request is a ticked block inside the existing 004 cancel confirmation; no extra step
  (web test `cover_cancel_confirmation_offers_the_group_request_to_handlers_only`).
- Group print page: no reason on it; each print recorded (`printed` events).
- **SC-004**: guardian لينا sees the Home card («ينتظر ردّكِ»); the card opens the detail, and «أنا قادمة» with
  an arrival time is one form post (answer 0.03 s): two taps from the card or the push.
- Not walked here: real push delivery and lock-screen replies (gate G3), staging timings (gate G4).

## Open gates (T074)

| Gate | What | Owner | Status |
|---|---|---|---|
| G1 | Arabic review of every new string (presence-*, presence-app-*, presence-ios-*; the three reasons, «سُلِّم», «أنا قادم/ة», «سيأتي شخص آخر», «اتصلوا بي», «ردود الأولياء») | founder with an Arabic-speaking school user | open |
| G2 | Law 18-07 retention period and the medical-label limit (`MEDICAL_LABEL_DAYS = 90`, proposed, R4) before real data | founder + legal review | open; job built, constant gated |
| G3 | Real devices: Android channel importance and unlock-required quick replies (API 31+); iPhone time-sensitive delivery and authentication-required actions (signed build, real APNs) | founder (devices) | open |
| G4 | Staging Workers: CPU and subrequests of a 40-pupil group confirm, the escalation consumer, queue operations per day | orchestrator at deploy | open; locally the 40-pupil confirm runs a fixed number of statements (access test) |

## Known simplifications (built, narrower than the mockups; none blocks an FR)

- Web: the «سُلِّم», cancel and compose dialogs are native `<dialog>`s, and the compose sheet opens on its own
  page rather than over the pupil record. A refused web send returns to compose with an error code; the typed
  fields are lost. The guardian answer is a plain form post that reloads the page, not an htmx swap. The Today
  "rail badge" is a count on the Today tab, and «ردود الأولياء n/m» on the cancelled row is text; the link is
  in the strip.
- The cancel confirmation's guardian text preview shows the default waiting place on web and iPhone; it does
  not follow a place typed afterwards (the sent text does).
- MCP: tools reuse the API projections; `mcp/dispatch.rs` strips `reason`/`reasonLabel` from every urgent
  request in any `presence_*` result (FR-039). Calls over MCP use 004's contact-attempt tool with
  `purpose = presence_request`.
- A group with many unanswered pupils sends one escalation alert per pupil to the owner (each a separate
  staff alert). If that is too noisy it is a founder question; not changed.

## Final checks (2026-12-20)

- `cargo build --workspace`; app and domain unit tests; `presence_web` (4), `mcp`, `log_privacy`,
  `demo_mailbox` with `--features demo` (9): pass.
- Full access suite: 546 passed, 1 failed (`entry_functions::sessions_expire…`, known before 038).
- App integration tests: failures only in the known files (attendance_records, groups_us3, navigation_us1,
  students_us2). `us6_us7` failed once in another run and passed in this one (flaky).
- `cargo run -p tokens -- parity`, `cargo run -p i18n-export -- --check`, `ios/ManbitnaAPI/sync-contracts.sh
  --check`, `node --test crates/worker/tests/` (12): pass.
- Android `:app:assembleDebug :app:testDebugUnitTest`: 458 tests, 0 failures. iPhone `xcb.sh test
  -only-testing:ManbitnaTests`: 567 tests, 0 failures.
- Not verified locally: the wasm32 Worker build (this machine's wasm target is broken; the worker crate's
  code, including `events.rs`, compiles natively), real devices (G3), staging budget (G4).

## Phase 10: cancel a session from anywhere (2026-12-23)

Walked in the browser on the demo school, Arabic, at 1024 px, with the confirmation and the session page also
at 375 px:

- Direction: from «حصص اليوم», a group's week and Spotlight («إلغاء حصة الأولى أ») the confirmation opens in one
  step; from the general timetable in two (the session's page first). Reason and confirm are two more (SC-009).
- Confirming without a reason returns the form with the error beside the choices. The typed reason shows only
  with «سبب آخر».
- Cancelling with the call opens the guardians' answers (13 pupils); the cancelled session's page keeps a button to
  them. Restoring says so and warns that the request is still open.
- A weekly slot of the published timetable asks for the date first.
- Teacher: the action is on their own coming session; a session with marks says why it cannot be cancelled.

When no pupil needs a request, because each has another session later that day or no guardian to ask, the page
says so in place of the call option.

Checks:

- Access suite `session_cancel::`: 6 tests. `presence_web`: 4 tests, one of them now following a cancellation with
  the call to the answers page. Full run of `app`, `access-tests`,
  `domain`, `db` and `seed`: 1,524 passed, 13 failed. All 13 failed before this phase: 11 in the app
  integration tests and two in the access suite (`editor_page_javascript…30kb`,
  `attendance_outstanding…rate_limits_remind`).
- Android: unit tests, Paparazzi snapshots and `assembleDemo` pass. iPhone: 626 tests pass.
- `tokens verify` and `parity`, `i18n-export --check`, contract sync and the iPhone source rules pass. CSS is
  26.9 of 27.0 KB gzip.

Open:

- T095: the quickstart was not walked on an emulator, a simulator or a device.
- G1 covers the new `session-cancel-*` and `session-restore-*` strings too.
- SC-010, the trial with five members of staff.
- The weekly slot is on the web only (FR-052).
