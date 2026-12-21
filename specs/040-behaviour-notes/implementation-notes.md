# 040 implementation notes (2026-12-20)

Decisions taken while building, and the server surface the web, API, MCP and app lanes build on.

## Decisions

- **Migration** is `migrations/0091_behaviour_notes.sql` (fixed by the orchestrator, not "next free").
- **Who reads a note** (FR-019, FR-026): one SQL predicate, `app.behaviour_note_readable(author)`: a
  current Director, or the note's author. The author keeps reading her own notes (and their threads)
  after her assignment ends, as FR-026's text says; writing, correcting and withdrawing re-check her
  current teaching or cover reach (`app.student_ids_in_reach`). If the founder decides otherwise
  (Inbox question "replies after a cover ends"), change that one function.
- **Guardian delivery** happens inside the send request, not in a queue job: 005's draft → preview →
  `publish_confirmed` creates one child-specific item per pupil in one statement (query count does
  not grow with pupils), and 005's alert intents carry the push fan-out to the queue (FR-043). A
  queue job could not publish (005 drafts are owned by the request's membership).
- **The family copy's notice body** is the fixed line `behaviour-family-item-body` («ملاحظة من المدرسة
  عن طفلكم») in the school's default language. 005 lists show it as the title; the note's text and
  motives live only in 040's tables (FR-031). The family reads them through
  `app.behaviour_note_for_item(notice_id)` (the item's **notice id**; the openapi path parameter
  `{itemId}` of `getFamilyBehaviourNote` is that notice id, as the 005 child-items JSON gives it).
- **Item closing rule** (FR-014, FR-029): `crates/db/src/inbox/child_items.rs` gets a list
  `CLOSES_ON_ACKNOWLEDGEMENT = ["behaviour_note"]`: such an item is not "open" once acknowledged in the
  current round (a correction asks again, so it comes back), and a closed one the recipient never
  opened is not listed (a withdrawal before opening makes it disappear).
- **Corrections** publish a 005 significant correction with a fresh acknowledgement; its 005 reason is
  the fixed `behaviour_note_history`, never the author's reason (FR-030, FR-031). Audit rows of
  `.corrected` and `.withdrawn` carry the same fixed reason (001's audit requires one).
- **Calls** use 004's contact attempts with purpose `other` (no `ALTER TYPE`), linked by a `called`
  event (research §10).
- **Forward** is refused for a note already with the family (it has an item); it creates the item with
  the director's ticks, the author as the reply participant (FR-017), and ends the author's window.
- **Export** audit row: action `behaviour_note.exported`, entity `behaviour_note_export`, reason = the
  director's purpose, `changes.note_ids` = the ids. Never text.
- **Staff pushes** (FR-035) go through the foundation's staff-alert carrier (migration 0091,
  `db::staff_alerts`, delivered by the queue's sweep) from `db::behaviour::alerts`, called inside the db
  actions: a send to the direction alerts the current directors once per send (opens the first note;
  a group's send stays one insert, FR-043); a direction acknowledgement or staff message alerts the
  author while she still reaches the pupil; the author's staff message alerts the directors; never the
  actor; a withdrawal alerts nobody. Route key `behaviour_note`, id = note id. A guardian's
  acknowledgement or private reply on a note's item alerts the author (`alerts::family_answered`, called
  from 005's receipt and thread handlers on web and API, announced after the commit).
- **Nav badge** (FR-019): `Actor.behaviour_unread` (one count query per director request, in
  `db::context::read_actor`) sets the «ملاحظات السلوك» entry's badge (`nav::Entry.badge`).
- **«يحتاج انتباهك»**: `AttentionProviders::default()` (crates/app/src/homes.rs) now registers
  `crate::behaviour::AttentionCards` (card kinds `behaviour_incident`, `behaviour_follow_up`; route key
  `behaviour_note`, `id` = note id, presentation `page`).
- **Demo seed `VERSION`** stays 19 (orchestrator bumps at merge). The foundation's temporary
  `inbox_child_items` exception in the demo template test is left alone (038 removes it).
- **Access lists**: the six tables are in `PRIVATE_TABLES` (the isolation suites chain it); they are not
  in `TENANT_TABLES`, which requires fixture rows in both schools from `tools/seed` fixtures.

## Server surface (Rust)

- `domain::behaviour`: `Kind` (`praise|concern|incident`, `.motives()`, `.icon()`), `Audience`
  (`direction|guardians|both`), `check_content`, `author_window_open`, `incident_card`,
  `follow_up_card`, limits (`BODY_MAX` 280, `REASON_MAX` 280, `STAFF_MESSAGE_MAX` 1000, `EXPORT_MAX` 200).
- `domain::Action::{WriteBehaviourNote, DirectBehaviourNotes}`.
- `db::behaviour`: `note(req, id) -> NoteRow`; `Refusal` (`Missing, Forbidden, Invalid(field),
  WindowClosed, Withdrawn, Stale, TooMany, PupilsUnconfirmed, Db`).
  - `send::{check, send(req, &NewNotes, Keys, item_body) -> Sent}` (`Sent.alert_intents` to announce).
  - `read::{compose, lesson_counts, list(Filter) -> Feed, timeline, family_note(notice_id), attention}`.
  - `direction::{detail(req, id, record_read), acknowledge -> bool (fresh), set_follow_up, record_call,
    staff_messages, send_staff_message, forward_preview, forward}`.
  - `versions::{correct -> Option<intent>, withdraw}`; `export::export(req, filter, purpose, id)`.
- `app::behaviour`: `kind_word`, `motive_word`, `motive_choices`, `family_motives`, `item_body(actor)`,
  `refusal(&Refusal) -> (ProblemCode, Option<message key>)`, `keys(now_ms)`, `export_csv`, `web_href`,
  `AttentionCards`, card constants.
- Strings: `behaviour-*` keys at the end of `locales/{ar,fr,en}.ftl` (block `## 040 behaviour notes`),
  exported to Android and iOS by `cargo run -p i18n-export`. Presets: `behaviour-motive-<kind>-<key>`
  with `$gender` (`motive_key("praise.helped_classmate")`).

## Left open (2026-12-20)

- **T018** web offline notes: the service-worker queue and replay exist (`static/sw/behaviour.js`), but
  offline the compose page and the preview are not cached, so a teacher cannot reach them on the web
  while offline. Android and iPhone queue notes offline (with the pupil's worded presets fetched when
  the register opened online).
- **T068**: the 200-note export CPU timing test in the devserver is not written (staging gate in
  `checklists/rollout.md`).
- **T077**: the quickstart was not run on the demo school.
- The director cannot open a family's private thread from the note detail (005 FR-014 reason step) on
  any platform; phones have no group/teacher feed filters; the child-items list carries no kind, so the
  Home card cannot say «قراءة الإشادة».
- Pushes are announced after the commit through the foundation's batched `announce_all` and
  `announce_staff` (send). Staff alerts of acknowledgements and staff messages are left to the sweep.
