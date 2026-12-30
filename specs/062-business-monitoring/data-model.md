# Data Model: Business monitoring

Feature `062-business-monitoring` adds no new database tables. It reads existing tables through three owner-owned `STABLE SECURITY DEFINER` functions in `migrations/0144_business_metrics.sql` and ships anonymous aggregates over OTLP/HTTP JSON to Grafana Cloud.

## SQL Functions

All three functions:
- Execute `PERFORM app.require_platform_actor();` first (allows `operator` and `system` actor kinds only; raises SQLSTATE `42501` otherwise).
- Use `SET search_path = pg_catalog, public, pg_temp`.
- Are revoked from `PUBLIC` and granted `EXECUTE` to `manbitna_app`.

### `app.business_metrics_schools()`

Returns `(school_id uuid, slug text, status text, currency text)` from `public.schools`. No contact details, names, or secrets.

### `app.business_metrics_hourly()`

Returns `(metric text, school_id uuid, dimension text, value bigint)`.

| Metric | Scope | `dimension` | Meaning |
|---|---|---|---|
| `schools_by_status` | Platform (`NULL`) | `provisioning` / `active` / `suspended` / `closed` | Count of schools in each lifecycle status |
| `sessions_today_scheduled` | School | `""` | Sessions on school's local date in `scheduled`, `changed`, or `taught` |
| `registers_today_submitted` | School | `""` | Registers submitted for school's local date |
| `registers_today_in_progress` | School | `""` | Registers currently in progress for school's local date |
| `presence_urgent_open` | School | `""` | Open urgent guardian presence requests |
| `presence_urgent_overdue` | School | `""` | Open urgent presence requests overdue > 15 min past `next_escalation_at` |
| `outbox_pending` | School | `""` | Pending `attendance_outbox` (`attempts < 6`) plus pending/leased dispatches |
| `outbox_stuck` | School | `""` | `attendance_outbox` rows with `processed_at IS NULL AND attempts >= 6` |
| `delivery_24h` | School | `email:sent`, `email:failed`, `push:sent`, `push:failed` | Dispatches finished in last 24h across inbox and staff alerts |
| `usage_daily_latest` | Platform (`NULL`) | `usage_daily.metric` | Most recent day's value per free-tier counter |
| `operator_access_active` | School | `""` | Currently open operator support accesses (`ended_at IS NULL`) |

### `app.business_metrics_daily()`

Returns `(metric text, school_id uuid, dimension text, value bigint)`. Covers all seven domains:

- Lifecycle & onboarding: `students_by_status`, `staff_active`, `groups_active`, `timetables_published`, `onboarding_milestone`, `invitations_by_role_status`.
- Engagement: `schools_active` (`1d`, `7d`, `30d`), `active_accounts` (`1d|7d|30d:<client>` and `1d|7d|30d:<role>`).
- School-day operations (7d): `sessions_7d`, `registers_7d`, `attendance_marks_7d`, `attendance_marks_source_7d`, `teacher_absences_7d`, `cover_decisions_7d`, `extra_sessions_7d`, `pupil_absences_7d`, `presence_requests_7d`, `presence_answers_7d`, `paper_sheets_7d`.
- Family & community: `notices_7d`, `notice_recipients_7d`, `notice_acks_7d`, `inbox_messages_7d`, `conversation_posts_7d`, `conversations_active`, `behaviour_notes_7d`, `activities_published_30d`, `activity_answers_30d`, `suggestions_open`, `suggestions_decided_30d`, `push_devices_active`, `delivery_7d`.
- Learning & live audio (7d): `progress_lessons_7d`, `progress_students_7d`, `progress_exercises_7d`, `progress_handins_7d`, `voice_lessons_7d`.
- Finance (exact minor units, `dimension = <currency>` or `<currency>:<sub-kind>`): `tuition_billed_minor`, `tuition_billed_30d_minor`, `tuition_collected_minor`, `tuition_collected_30d_minor`, `tuition_allocated_minor`, `tuition_unapplied_credit_minor`, `tuition_payments_30d`, `tuition_receipts_30d`.
- Support (30d): `operator_accesses_30d`.
