# Research: Guardian Presence Request (038)

Each entry: decision, rationale, alternatives considered. No open technical clarification remains;
the gates that cannot be settled locally are listed at the end.

## R1. A presence request is a 005 child-specific item type

- **Decision**: Every per-pupil request is one 005 child-specific item (005 FR-032) of type
  `presence_request`. 038 adds its own tables keyed by that item: the request detail, the group, the
  answers, the hand-over and the request events. Recipients, the send-time snapshot, read-time
  re-check, opened/acknowledged tracking, reminders, private reply, corrections and the audit trail
  come from the foundation.
- **Rationale**: 005 FR-032 says item types reuse 005 delivery and add their own answer, states and
  closing rule. One delivery path for 038 and 040 keeps one access check and one push path.
- **Alternatives**: a 005 notice of a new kind filtered out of the inbox (rejected by 005 FR-033 and
  founder option A); a standalone 038 delivery path (duplicates audience, push and tracking).

## R2. Storage shape

- **Decision**: `presence_requests` (1:1 with the item: urgency, reason code, subject, message,
  waiting place, note, reply-by, slots policy, group id, cancelled session id, state),
  `presence_request_groups` (one per group confirm), `presence_request_slots`, `presence_answers`
  (append-only), `presence_handovers` (one per request, insert-only), `presence_request_events`
  (append-only history), plus one school setting column for the escalation delay. Two migrations: one that only adds the
  `presence_request` value to `contact_purpose` (a new enum value cannot be used in the transaction
  that adds it; house pattern of `0062_client_kind_ios.sql`), then one with everything else.
- **Rationale**: the answer, hand-over and pupil link do not fit a notice row (NOTES Q1). Append-only
  tables satisfy constitution IV without update triggers on history.
- **Alternatives**: JSON payload on the foundation item (no constraints, no RLS per column); separate
  migrations per table (more shared-file churn, no benefit).

## R3. Reasons are codes; the medical label is rendered, never stored as text

- **Decision**: `reason` is an enum: `teacher_absent`, `medical_emergency`, `programme_finished`.
  Labels come from the catalog. Read projections drop the reason for non-handlers and for every MCP
  result of an urgent request (FR-003, FR-039). Logs carry no reason, not even the code (constitution
  observability, SC-005).
- **Rationale**: one place to hide the label; translation stays in Fluent.
- **Alternatives**: store the Arabic label (untranslatable, leaks in dumps).

## R4. Retention of the medical label

- **Decision**: requests keep no automatic removal in v1 (FR-035). Proposed label limit: 90 days
  after the request closes, a scheduled retention job replaces `medical_emergency` with
  `urgent_reason_removed` and appends a `retention.reason_removed` event. The period is a constant,
  confirmed with the founder and the Law 18-07 review before real data (gate G2).
- **Rationale**: FR-003 asks the plan for a limit shorter than the request's own retention. A school
  rarely needs the reason once the child has been collected.
- **Alternatives**: delete the request (loses "who took the child"); keep forever (fails FR-003).

## R5. Current answer

- **Decision**: answers are inserted only; the current answer per (request, guardian) is the latest
  row. Inserts are refused once the request is closed (FR-015) by the insert function, under the same
  row lock as the hand-over.
- **Rationale**: history kept by construction; the close race is resolved in one function.

## R6. Escalation runs from a delayed queue message, with the existing tick as backstop

- **Decision**: when an urgent request is sent, the server enqueues one message
  `presence.escalate_check {school_id, request_id, level}` on the existing `EVENTS_QUEUE` with
  `delay_seconds` = the school's delay (5–30 min, within the Queues 12-hour limit). The consumer enters
  that school's 001 context, re-reads the request, and if it is still open with no answer and no call
  logged it appends an idempotent `escalated` event (unique on request + level), writes the
  `presence.urgent.escalated` outbox row and enqueues the next level (backup) with the same delay.
  «اتصلوا بي» escalates inside the answer transaction. A backstop job on the existing `*/10` tick
  (`Cadence::EveryTick`) lists schools the way `outbox_sweep` does and escalates any request whose
  `next_escalation_at` passed more than two minutes ago, in case a message was lost. *Amended
  2027-01-01*: the tick is hourly outside 06:00 to 17:59 UTC (001 research R16), so a lost message can
  then delay an escalation by up to an hour. The delayed message itself is unchanged. Target: the 005
  FR-021 owner, then backup; if either is not a request handler (FR-005), an administrator, then the
  director.
- **Rationale**: the only cron fires every 10 minutes, so a cron-only design escalates up to 10 minutes
  late (fails SC-003). Delayed queue messages already exist in the codebase (`delay_seconds` in
  `crates/worker/src/adapters.rs`, `crates/worker/src/consumer.rs`), cost two or three queue operations
  per urgent request (free tier: 10k a day), add no cron trigger, and do not wake the database every
  minute (a one-minute cron would keep Neon's free compute from suspending).
- **Alternatives**: a second `* * * * *` cron (keeps Neon awake 24/7, needs a cross-school sweep each
  minute); changing the single cron to every minute (runs every tick job 10× more); Durable Object
  alarms (paid plan); escalating lazily on page reads (misses idle offices).

## R7. Group request in one confirm

- **Decision**: the 004 cancel confirm calls one SQL function that cancels the session (existing
  path), creates the group, the per-pupil items and requests set-based, and writes the outbox rows.
  Push fan-out runs in queue batches (037). A 40-pupil group is one round trip from the Worker.
- **Rationale**: 10 ms CPU and 50 subrequests (FR-045); atomic: no cancelled session without its
  request when the box was ticked.
- **Alternatives**: one request per HTTP call (N round trips); request after cancel commit (partial
  failure leaves families uninformed).

## R8. Exclusions from the group request

- **Decision**: excluded when the pupil has another published session later that day (003/004
  timetable), when 002's adult-learner indicator is set, or when the pupil is 18 or over on the
  request day computed from date of birth in the school timezone; no date of birth means indicator
  only (FR-012). The confirmation shows each with its reason.

## R9. Calls reuse 004 contact events

- **Decision**: add purpose `presence_request` and a nullable `presence_request_id` link to the 004
  contact event, recorded through the existing call sheet; the call also appends a request event.
- **Rationale**: one call log (004 FR-024), one outcome list.

## R10. Lock-screen quick replies

- **Decision**: iPhone: notification category with «أنا قادم/ة» and «اتصلوا بي» actions marked
  authentication-required. Android: notification actions requiring unlock (API 31+); below API 31 the
  notification shows no actions and opens the app. «أنا قادم/ة» from the lock screen records
  "coming, no arrival time" (FR-031).
- **Alternatives**: no quick replies (slower answer; founder approved them in the mockup).

## R11. Print of the collection list

- **Decision**: a server-rendered print page (browser print, no PDF) listing pupil, guardians asked,
  answer and collector, never the reason; opening it appends `printed` to the request history.

## R12. Request handlers and visibility

- **Decision**: one domain predicate `is_request_handler(membership)` = director or administrator.
  Every read and write of 038 checks it, plus the guardian path (current verified link). The office
  home card types (FR-046), Today strip (FR-023) and pupil-page banner use the same predicate.

## R13. Clients

- **Decision**: office: web, Android, iPhone; guardian: web (including the installed web app),
  Android, iPhone, with the 005 FR-033 placement. Both apps in the same change; `tokens parity` passes.

## Gates that cannot be settled locally

- **G1** Arabic copy review by an Arabic-speaking school user (FR-042).
- **G2** Retention under Law 18-07 and the medical-label period (R4) before any real data.
- **G3** Physical devices: Android channel importance and lock-screen actions; iPhone time-sensitive
  delivery and authentication-required actions (needs a signed build).
- **G4** Staging CPU, subrequests and queue operations for the group confirm and the escalation
  consumer (FR-045).

## R14. One cancel function for every entry point *(2026-12-22)*

- **Decision**: `db::session_cancel::cancel` decides the path. An undecided confirmed absence on the session:
  004's cover decision `cancelled`. An extra session: 039's cancel. Otherwise: 003's cancel with reason
  `office` or `teacher`. Each path then writes one `session_cancellations` row in the same transaction.
- **Rationale**: the same action from a timetable and from the cover desk must leave the same state (FR-060).
- **Alternatives**: a link from each screen to the flow that owns it (three different forms, the present
  problem); draft then publish (two pages, and a teacher cannot publish).

## R15. History in its own insert-only table

- **Decision**: `session_cancellations` holds each cancellation and restoration with actor, channel, reason
  and what families were sent. `sessions.cancel_reason` stays the cached state.
- **Rationale**: the three paths keep their history in three places, and none records the notice choice.
- **Alternatives**: columns on `session_changes` (cover decisions never write there).

## R16. Who may cancel

- **Decision**: a pure domain rule over facts read once: role, regular teacher on the date, assignment,
  covered, started, ended, marks. The page, API, Spotlight and MCP all call it. Rules live in Rust; SQL
  keeps tenant isolation.
- A substitute is refused because the office arranged that cover and must hear of the problem directly.

## R17. The families' notice

- **Decision**: an outbox row written with the cancellation; the queue consumer creates one 005 notice for
  the group's guardians, minus those of pupils in the group request. The key is the cancellation id, so a
  repeated message creates nothing. A restoration sends a linked follow-up to the first notice's recipients.
- **Rationale**: same shape as 039's notice, which is already built and tested.

## R18. Presence reason "session cancelled" and installed apps

- **Decision**: store `session_cancelled`. In the API, omit `reason` for it and send only `reasonLabel`.
- **Rationale**: the iPhone client generated from the contract refuses an unknown enum value, so installed
  apps would fail to open the request. Both apps already display `reasonLabel`, and `reason` is optional.
- **Alternatives**: reuse `teacher_absent` (tells families something untrue); a new enum value (breaks
  installed iPhone apps).

## R19. Reaching the action from a timetable block

- **Decision**: a block still opens the dated session page, where «إلغاء الحصة» is a visible button. On wide
  screens a block also has a small menu with the action. A block that is too short shows no menu.
- **Rationale**: two taps everywhere (SC-009), and a link inside a link is invalid HTML.
- **Alternatives**: long press (not discoverable, no keyboard equivalent); a button on every block (does not
  fit narrow blocks).
