# 047 School activities: research

Read on main at fb08b20f. Migration numbers are fixed at merge time (next free today: 0098).

## R1 Invitations are 005 child-specific items
**Decision**: one `activity_invitation` item per invited pupil, published through the existing
pupils-audience draft and `inbox::publish_confirmed`, as 038 does.
**Why**: recipients, per-pupil copies, re-check at read, reminders, private reply, guardian Home card
and child-page list already exist (005 FR-029 to FR-036).
**Rejected**: own recipient tables (rebuilds 005); a plain notice (lands in «الرسائل», against FR-009).

## R2 Answers and state are 047 tables, rules are Rust
**Decision**: activity tables with tenant RLS only; who may read or write, the deadline, the current
answer and supervisor access are pure functions in `crates/domain/src/activities.rs`. No new SQL
function and no policy.
**Why**: project rule (rules in Rust). History is kept by granting only SELECT and INSERT on answers,
replies and events.

## R3 Change of date or time
**Decision**: `activities.round` increments; an answer or supervisor reply counts only for the current
round. Old rows stay.
**Why**: "ask again" (FR-022) without rewriting history.

## R4 Who is a supervisor
**Decision**: a supervisor row holds `person_id` and a kind (teacher, staff, guardian). Access is that
row: accepted, not removed, and the activity day not over. Checked at every read.
**Why**: one person can be staff and guardian (constitution III); membership ids are per role.
A supervisor without an account is answered for by the office.

## R5 Group chats follow the activity
**Decision**: two new 031 segment kinds, `activity_supervisors` and `activity_guardians`, evaluated
live by the existing access query.
**Why**: membership follows supervisors and answers with no sync job (FR-020). This is the 031
amendment (FR-021).
**Rejected**: `committee_member` rows kept in step by hand.

## R6 Notifications
**Decision**: no new category. Invitations, reminders and supervisor requests use `school_notices`;
date change and cancellation use `essential_notices`. The Home card exists whatever the push does.
Direction feed (041): one entry per supervisor reply, and one per activity per day for new answers.
**Why**: a 13th category costs a preference row and an Android channel for little. Per-answer feed
entries would flood the director.

## R7 Sending cost
**Decision**: send is one confirmed publish (set-based, as 038's group send). Push fan-out stays on the
events queue.
**Open**: staging must measure CPU at 200 pupils. If over 10 ms, split the publish by 40 pupils in the
queue consumer.

## R8 Register mark (FR-025)
**Decision**: the roster query adds an optional `activity` name to a pupil who participates in a
published activity overlapping the session. Web, Android and iPhone show «في نشاط». No mark is written.
Installed apps ignore the new field. An offline register cached before the answer will not show it.

## R9 Printing
**Decision**: a server PDF through 045 (`print/table.html`), with the two tick columns. Phone numbers
only with `contact_visibility`, chosen at print time.

## R10 Adult pupils
**Decision**: no invitation and no self-answer; the office records the answer.
**Why**: child items reach guardians only. The spec edge case was corrected to say this.

## R11 Teacher clashes
**Decision**: list the overlapping sessions and link to each session page, where 038's cancel and 004's
cover already live.
