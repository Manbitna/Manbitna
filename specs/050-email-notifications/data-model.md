# Data model

## notification_email_preferences (new)
`school_id`, `membership_id`, `category` (all 12 codes), `enabled`, `updated_at`; key (school, membership, category). RLS and policies as `notification_preferences` (own rows; system job reads). Absent = off.

## inbox_dispatches
Drop the check that feature rows are push only. One email row per (intent, recipient or membership and pupil), no registration.

## staff_alert_dispatches
Add `channel` (`push` default, `email`); unique per (alert, channel, target).

## inbox_alert_intents and staff_alerts
No new column. The variant (published, corrected, reminded, changed, cancelled, restored, call requested) is read from the event code and the source record when the dispatch is claimed (`crates/db/src/inbox/facts.rs`). The only schema addition for lines is `app.behaviour_note_alert_pupil` (migration 0105), which gives the sender the pupil of one note.

## Titles
Nullable `title` text, trimmed, 1 to 120 characters, on `inbox_notice_revisions`, `inbox_drafts`, `suggestions` and `inbox_threads`. Set at creation; only a notice correction changes it. Existing rows stay empty. Access rules of each table are unchanged.

## Message facts (not stored)
`key` (inventory row and variant: published, corrected, reminded, changed, cancelled, restored), and optional `child_first_name`, `child_full_name`, `teacher_name`, `group`, `room`, `date`, `old_date`, `start`, `end`, `title`, `count`, and for the content in [contracts/content.md](contracts/content.md):

| Fact | Source |
|---|---|
| place | presence request `waiting_place`; activity `place` |
| deadline | presence request `reply_by` |
| sent time | presence request `sent_at` |
| sender | «الإدارة», the teacher's name, or «وليّ الأمر», from the author's role |
| old date and time | activity `rescheduled` event data; extra session event `before` |
| conversation name | `conversations.name` |
| decision | `suggestions.state` |
| status | attendance mark (present, absent, late), absence state |
| progress kinds | which record types were saved, never their values |
| acknowledgement wanted | notice revision `request_acknowledgement` |
| substitute, absent teacher, session count | cover decision and teacher absence |
Never read: reasons, notes, message or post bodies, marks, amounts, contacts.

## Skipped emails
Migration 0107 adds the `emails_skipped` usage metric: a count per day, never which message.

## Dispatch states
Unchanged: pending, leased, accepted, skipped, failed. An email past capacity stays pending until the next quota day, then `skipped: quota_expired` after 23 hours.
