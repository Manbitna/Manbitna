# Data model · 031 school conversations (`migrations/0081_school_conversations.sql`)

All entities belong to one school (`school_id uuid NOT NULL REFERENCES schools (id)`), use tenant-qualified composite keys and foreign keys, enforce `app.enable_tenant_rls`, and rely solely on 001's request context (`app.current_school_id()`, `app.current_person_id()`, `app.current_membership_id()`, `app.current_actor_role()`). No new `app.*` SQL functions are added.

## Extensions to 005 tables

- `inbox_drafts`: add `discussion_enabled boolean NOT NULL DEFAULT false`.
- `inbox_notices`: add `discussion_enabled boolean NOT NULL DEFAULT false`, plus `CHECK (NOT (audience_kind = 'attendance' AND discussion_enabled))`.
- Existing notices keep `discussion_enabled = false`. Publishing with `discussion_enabled = true` requires the school's `notice_discussions_enabled = true` and forbids `group_recipients = 'students'`; when accepted, it atomically inserts one `conversations` row with `kind = 'notice_discussion'` and `notice_id = notice.id`.

## New tables

| Table | Primary / Unique Keys | Core Columns & Constraints |
|---|---|---|
| `conversation_settings` | `PK (school_id)` | `group_chat_enabled boolean DEFAULT false`, `notice_discussions_enabled boolean DEFAULT false`, `updated_at timestamptz` |
| `conversations` | `PK (id)`, `UNIQUE (school_id, id)`, `UNIQUE (school_id, notice_id)` | `kind IN ('notice_discussion','group_room')`, `notice_id uuid`, `name text (1..80)`, `purpose text (0..300)`, `created_by_membership_id uuid`, `moderator_membership_id uuid`, `state IN ('active','paused','closed','archived')`, `access_generation bigint >= 1`, `last_change_pos bigint >= 0`, `last_post_pos bigint >= 0`, `pinned_post_id uuid`, `pinned_text text (<=500)`, `created_at`, `updated_at` |
| `conversation_segments` | `PK (id)`, `UNIQUE (school_id, id)` | `conversation_id uuid`, `segment_kind IN ('all_staff','teachers_only','group_teachers','group_guardians','committee_member')`, `group_id uuid`, `membership_id uuid`, `starts_on date`, `ends_on date`, `added_by_membership_id uuid`, `created_at` |
| `conversation_member_windows` | `PK (school_id, conversation_id, membership_id)` | `joined_at timestamptz`, `history_from_pos bigint >= 0`, `last_verified_at timestamptz`, `ended_at timestamptz` (narrows history on rejoin; never independently grants access) |
| `conversation_posts` | `PK (id)`, `UNIQUE (school_id, id)`, `UNIQUE (school_id, conversation_id, post_pos)` | `conversation_id uuid`, `post_pos bigint > 0`, `kind IN ('message','question','answer','poll','correction')`, `author_membership_id uuid`, `author_role role CHECK (author_role <> 'student')`, `author_name_snapshot text`, `parent_post_id uuid`, `quoted_post_id uuid`, `corrects_post_id uuid`, `is_official_answer boolean`, `body text (1..2000)`, `body_norm text`, `hidden_at timestamptz`, `hidden_by_membership_id uuid`, `hidden_reason text (<=500)`, `created_at` |
| `conversation_poll_options` | `PK (id)`, `UNIQUE (school_id, id)`, `UNIQUE (school_id, post_id, option_index)` | `post_id uuid`, `option_index smallint (0..5)`, `label text (1..120)` |
| `conversation_votes` | `PK (school_id, post_id, membership_id, vote_kind)` | `conversation_id uuid`, `vote_kind IN ('useful','like','poll')`, `poll_option_id uuid`, `active boolean`, `updated_at` |
| `conversation_changes` | `PK (school_id, conversation_id, change_pos)` | `change_kind IN ('post_created','post_hidden','post_corrected','vote_updated','poll_updated','pin_updated','state_changed','moderator_changed')`, `post_id uuid`, `recorded_at` |
| `conversation_participation` | `PK (school_id, conversation_id, membership_id)` | `last_read_pos bigint >= 0`, `muted boolean DEFAULT false`, `updated_at` |
| `conversation_reports` | `PK (id)`, `UNIQUE (school_id, id)` | `conversation_id uuid`, `post_id uuid`, `reporter_membership_id uuid`, `reason text (1..500)`, `status IN ('open','reviewed','dismissed')`, `reviewed_by_membership_id uuid`, `review_note text`, `created_at`, `reviewed_at` |
| `conversation_moderation_events` | `PK (id)`, `UNIQUE (school_id, id)` | `conversation_id uuid`, `action IN ('hide_post','pin_post','unpin_post','close','reopen','pause','archive','assign_moderator','report_reviewed','correction')`, `target_post_id uuid`, `actor_membership_id uuid`, `reason text (1..500)`, `recorded_at` |
| `conversation_write_receipts` | `PK (school_id, membership_id, client_id)` | `operation text`, `conversation_id uuid`, `payload_digest bytea (32B)`, `result_id uuid`, `result_pos bigint`, `created_at` |
| `conversation_delivery_outbox` | `PK (id)`, `UNIQUE (school_id, conversation_id, change_pos, channel)` | `conversation_id uuid`, `change_pos bigint`, `channel IN ('live','push')`, `cursor_membership_id uuid`, `attempts smallint`, `complete boolean`, `last_enqueued_at`, `created_at` |

## State transitions & invariants

- **Conversation state**: `active` → `paused` (automatically when the designated moderator ceases to be an active staff membership on `school_day`, or manually by office/moderator), `paused` → `active` (when an active staff moderator is assigned/reinstated), `active`/`paused` → `closed` (readable history, no new shared posts; private 005 threads remain open), `closed` → `active` (reopen by moderator/office with reason), any → `archived` (removed from default active list; authorised historical reads remain available).
- **Ordering**: Every mutating transaction locks `conversations` (`FOR UPDATE`), increments `last_change_pos` (and `last_post_pos` for posts), and appends to `conversation_changes`. Readers never advance past an uncommitted lower position.
- **Eligibility & history floor**:
  - `notice_discussion`: eligible iff caller is adult (`actor_role <> 'student'`) AND (caller is the notice's `author_id` OR caller is in `inbox_recipients` for `(notice_id, person_id, actor_role)` AND still holds an active qualifying relationship today for their `inbox_recipient_paths`!).
  - `group_room`: eligible iff caller is adult (`actor_role <> 'student'`) AND caller matches at least one currently active `conversation_segments` rule on `school_day` (`all_staff` → active non-guardian/non-student membership; `teachers_only` → active teacher membership with active staff record; `group_teachers` → active teacher teaching or covering `group_id` today; `group_guardians` → active guardian with verified current `guardian_link` to a student currently enrolled in `group_id`; `committee_member` → exact active `membership_id`) OR caller is the active `moderator_membership_id`.
  - When an eligible member first reads/writes a room, a `conversation_member_windows` row is recorded with `history_from_pos = 0` for initial members present at room creation and `history_from_pos = conversations.last_post_pos` for newly qualifying joins or rejoins after a recorded `ended_at` gap. Posts, quotes, pins, counts, and search results are strictly filtered to `post_pos >= history_from_pos` and `hidden_at IS NULL`.
- **Attribution**: For `author_role = 'guardian'`, queries return `author_name = NULL` (client renders localised `وليّ أمر`) whenever `app.current_actor_role() = 'guardian'`, and return `author_name_snapshot` alongside the role label for staff/moderators.
- **Privacy & minimisation**: No new personal-data fields on `persons`, `students`, `guardians`, or `staff`. No message content, author name, or private excerpt is ever placed in `conversation_delivery_outbox`, queue payloads, or WebSocket frames.
