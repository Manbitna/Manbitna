# Web routes: behaviour notes (040)

All under `/s/{slug}/{role}/`. htmx swaps; every form works without JavaScript. Forms over a page use the
shipped `.sheet` (centred modal from 600 px, bottom sheet below; FR-037). Same rules and SQL as the API.

| Method | Path | Who | What |
|---|---|---|---|
| GET | `behaviour-notes/new?students=…&session=…&group=…` | teacher (assigned or covering), director | Compose sheet: step 1 kind and motives, step 2 audience and family preview (FR-002, FR-004 to FR-011) |
| POST | `behaviour-notes/preview` | same | Family copy per pupil (fragment) |
| POST | `behaviour-notes` | same | Send; redirects back to the register row or page it came from with a toast (FR-002) |
| GET | `behaviour-notes` | director: feed «ملاحظات السلوك»; teacher: «ملاحظاتي» | Filters `unread`, `kind`, `follow_up`, `group`, `author`; uniform rows (FR-019, FR-024) |
| GET | `behaviour-notes/export.csv` | director | Audited CSV, ≤ 200 notes (FR-031a) |
| GET | `behaviour-notes/{id}` | director, author | Detail, versions, events, staff thread; records a read |
| GET/POST | `behaviour-notes/{id}/correct` | author within window | Sheet with original shown, reason required (FR-027) |
| GET/POST | `behaviour-notes/{id}/withdraw` | author within window, director | Dialog, reason required (FR-029) |
| POST | `behaviour-notes/{id}/acknowledge` | director | FR-020 |
| GET/POST | `behaviour-notes/{id}/forward` | director | Sheet: recipients (005 FR-030), signed word, acknowledgement, preview (FR-021) |
| POST | `behaviour-notes/{id}/follow-up` | director | Set the date (`on`), close it as done (`done`) or cancel it (`clear`) (FR-023, FR-045) |
| GET/POST | `behaviour-notes/{id}/call` | director with contact permission | 002 call sheet, then 004 outcome linked to the note (FR-022) |
| POST | `behaviour-notes/{id}/messages` | author, director | Staff thread message (FR-017) |
| GET | `students/{id}?tab=behaviour` | director (all, term counts), teacher (own notes) | «السلوك» tab and «ملاحظة سلوك» header action (FR-004, FR-025, FR-026) |
| GET | `family/items/{itemId}` | guardian | Foundation 005 item page; 040 supplies the `behaviour_note` renderer (FR-016) |

Changed existing pages:

- Teacher register (`attendance/teacher/register.html`) and the director's office register: the
  `register_row` macro gets an optional «ملاحظة» button with the lesson's count (FR-002).
- Teacher group page (`schedule/teacher_group.html`): row checkboxes and «ملاحظة سلوك للمحدَّدين (N)» (FR-004).
- Nav rail (`crates/app/src/nav.rs`): «ملاحظات السلوك» in التواصل والإدارة for directors with an unread badge;
  «ملاحظاتي» in المجتمع المدرسي for teachers (FR-019, FR-024).
