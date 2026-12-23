# Data Model: Guardian Presence Request (038)

All tables carry `school_id`, use RLS on `app.current_school_id()` (001), and are written only through
SQL functions revoked from `PUBLIC` (FR-043). History tables are insert-only: no `UPDATE` or `DELETE`
grant, except the retention job of R4 (one documented function).

**Foundation (not built by 038)**: the 005 child-specific item, its recipients and per-recipient
tracking (005 FR-029–FR-036); the 037 outbox and categories (037 FR-015–FR-022); the «يحتاج انتباهك»
card registry (027 FR-028–FR-033). 038 references them by id and registers its item type, card types
and push events.

## presence_requests

One row per pupil request; 1:1 with a foundation child-specific item of type `presence_request`.

| Field | Type | Rule |
|---|---|---|
| id | uuid | = foundation item id |
| school_id | uuid | RLS |
| pupil_id | uuid | 002 student, enrolled; FR-001 |
| urgency | enum `urgent`, `non_urgent` | FR-001 |
| reason | enum `teacher_absent`, `session_cancelled` (*2026-12-22*, group requests only, FR-054), `medical_emergency`, `programme_finished`, `urgent_reason_removed`, null | required when urgent, null otherwise (FR-002); `urgent_reason_removed` only via retention (R4) |
| note | text ≤ 280, null | urgent only (FR-002) |
| waiting_place | text ≤ 80, null | null renders «مكتب الإدارة» (FR-010) |
| subject, message | text, null | required when non-urgent (FR-004) |
| slot_policy | enum `slots`, `slots_or_propose`, `guardian_proposes`, null | non-urgent (FR-004) |
| reply_by | date, null | required when non-urgent |
| group_id | uuid, null | presence_request_groups |
| cancelled_session_id | uuid, null | 004 session, group requests only |
| sent_by | membership id | request handler (FR-005) |
| sent_at | timestamptz | |
| state | enum `open`, `handed_over`, `closed`, `cancelled` | `handed_over` urgent only, `closed` non-urgent only; transitions below |
| next_escalation_at | timestamptz, null | urgent and open only (R6) |
| escalation_level | smallint 0–3 | 0 none, 1 owner, 2 backup, 3 call logged |

Constraints: partial unique index on `(school_id, pupil_id) WHERE urgency='urgent' AND state='open'`
(FR-008). `state` changes only through the close functions (hand-over, cancel, expiry), each appending
an event; it is a cached status of the event log, not an edit of history.

### State transitions

```text
urgent:     open ──hand-over (FR-025)──▶ handed_over
            open ──cancel with reason (FR-026)──▶ cancelled
non-urgent: open ──office closes (meeting held or settled)──▶ closed
            open ──cancel with reason──▶ cancelled
            open + answered            → Home card leaves (FR-018); state stays open
            open + reply_by passed, no answer → office card "to follow up" (FR-046); state stays open
```

## presence_request_groups

| Field | Type | Rule |
|---|---|---|
| id | uuid | |
| school_id | uuid | |
| session_id | uuid | the cancelled 004 session |
| waiting_place | text ≤ 80, null | FR-010 |
| created_by, created_at | | request handler |
| excluded | jsonb list of {pupil_id, cause: `other_session` \| `adult_learner` \| `age_18`} | shown on confirm (FR-012); snapshot |

## presence_request_slots

Non-urgent only; up to 5 per request (FR-004): `id`, `request_id`, `starts_at`, `duration_min`.

## presence_answers (append-only)

| Field | Type | Rule |
|---|---|---|
| id | uuid | |
| request_id | uuid | |
| guardian_id | uuid | must be a recipient still linked at insert (re-check) |
| kind | enum `coming`, `someone_else`, `call_me`, `slot`, `propose` | urgent: first three; non-urgent: last two (FR-013, FR-014) |
| eta_min | smallint in (15, 30, 60), null | null for lock-screen «أنا قادم/ة» (FR-031) |
| other_name | text ≤ 80, null | `someone_else` (FR-035) |
| other_relationship | text ≤ 40, null | `someone_else` |
| slot_id | uuid, null | `slot` |
| proposed_at | timestamptz, null | `propose` |
| source | enum `app`, `lock_screen`, `web` | |
| created_at | timestamptz | |

Current answer = latest row per (request, guardian). Insert refused when the request is not `open`
(FR-015), checked under the request row lock.

## presence_handovers (insert-only, one per request)

`request_id` (unique), `collector_kind` (`guardian`, `named_person`, `other`), `guardian_id` null,
`collector_name` ≤ 80, `collector_relationship` ≤ 40, `recorded_by`, `recorded_at` (FR-025).

## presence_request_events (append-only history, FR-032)

`id`, `request_id`, `kind`, `actor` (membership or guardian or `system`), `at`, `data` jsonb without
free text other than the cancel reason.

Kinds: `sent`, `delivered`, `not_reached`, `opened`, `answered`, `reminded`, `escalated`
(level, target), `called` (contact event id), `printed`, `handed_over`, `cancelled` (reason ≤ 280),
`closed`, `retention.reason_removed`. Unique `(request_id, kind, level)` for `escalated`.

## session_cancellations (insert-only, FR-061) *(added 2026-12-22)*

| Field | Type | Rule |
|---|---|---|
| id | uuid | chosen when the confirmation opens; a second confirm with the same id writes nothing |
| school_id | uuid | RLS |
| session_id | uuid | one dated session |
| kind | enum `cancelled`, `restored` | |
| reason_code | enum `teacher_absence`, `school_circumstance`, `too_few_pupils`, `other`, null | required for `cancelled` except an extra session (FR-050); null for `restored` |
| reason_text | text 3 to 280, null | required with `other`, null otherwise |
| actor | membership id | |
| channel | enum `web`, `android`, `iphone`, `mcp` | |
| lifts_id | uuid, null | the cancellation a `restored` row lifts |
| notify_families | boolean | the choice made (FR-055); always true for an extra session (039 FR-032) |
| cover_decision_id | uuid, null | when 004's decision was recorded (FR-060) |
| created_at | timestamptz | |

The group request points to the session (`presence_request_groups.session_id`), so a request sent later
(FR-057) needs no change here. At most one group request per cancellation.

Two insert-only companions, both under RLS: `session_cancellation_notices` (`cancellation_id`, `notice_id`),
one notice per row so the queue may repeat its work, and `session_cancellation_seen` (`cancellation_id`,
`membership_id`, `seen_at`), who of the direction opened it (FR-058).

```text
scheduled | changed ──cancel (office, or own teacher before the start)──▶ cancelled
cancelled (reason office or teacher) ──restore (office, before the start)──▶ scheduled | changed
```

A session cancelled through a cover decision is changed by a new decision at the cover desk (004).
`sessions.cancel_reason` keeps its values: `office`, `teacher_absence`, `teacher` (now also for an ordinary
session).

## Changes to existing tables

- **004 contact event**: add purpose `presence_request` and nullable `presence_request_id` (R9).
- **School settings**: `presence_escalation_minutes` smallint, default 10, check 5–30 (FR-027).

## Projections (no new storage)

- **Office tracking row**: pupil, first guardian name + relationship, current answer, minutes since;
  reason only for request handlers on the tracking page (FR-003, FR-021).
- **Guardian detail**: own child only; reason; waiting place; own current answer; co-guardians'
  name, current answer and ETA, never numbers (FR-016).
- **MCP**: as office tracking, reason omitted for every urgent request (FR-039).
- **Print list**: pupil, guardians asked, answer, collector; never reason (FR-025).

## Personal data added (FR-035)

`other_name`, `other_relationship`, `collector_name`, `collector_relationship`, the
`medical_emergency` code. Visible to request handlers and the pupil's recipient guardians only.
