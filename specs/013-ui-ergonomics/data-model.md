# Data model: 013 UI ergonomics

No schema change and no migration. This feature adds read projections and view models only.

## Reads added or extended

| Read | Where | Adds | Scope and bound |
|---|---|---|---|
| Week calendar metadata | `crates/db/src/timetable/reads.rs` | For a 7-day window: each date's weekday, whether it is a weekly rest day for the school, published calendar exceptions (name, scope: whole school or programmes) and which of the viewer's programmes teach that weekday | One query per request; programmes limited to the viewer's (teacher assignments/cover, child enrolments, own enrolments; all for office) |
| Register submitter | `crates/db/src/registers.rs::load_context` | `submitted_by` person display name, `submitted_at` | LEFT JOIN through memberships → persons inside the existing query; ended memberships kept |
| Preview slots for many versions | `crates/db/src/timetable/slots.rs` (`list_many`) | Active slots for a set of version IDs, reusing `SLOT_COLUMNS` | One query with `ANY(uuid[])` |
| People facets and flags | `crates/db/src/persons.rs::list_people` | Counts (all, without visible email, form of address unset, invited) over the unpaged search; per person: account linked (bool), latest invitation state | One CTE for counts + page; flags in the existing bulk membership read; account IDs never exposed |

## View models (Rust, in `crates/app/src`)

### WeekGrid (`ui.rs`, extended)

- `days: [GridDay; 7]` in school week order; each `GridDay` has `weekday`, optional `date`,
  `is_today`, `shade: Option<DayShade>` and `slots`.
- `DayShade`: `RestDay` | `Holiday { name }` | `Closure { name, scope: Whole | Programmes(names) }`.
  A shaded day still renders slots that the shade does not cancel (FR-003).
- `GridSlot`: group, time range, room, `marks: Vec<SessionMark>`, lane `col/cols`, `href`.
- `SessionMark`: `Cancelled` | `RoomChanged` | `TimeChanged` | `Cover` | `Substitute`, each rendered
  as icon + word (FR-005). Several marks may apply to one session.
- `overflow`: per cluster when more than four sessions overlap or a session is too short to keep a
  44 px target: the visible lanes plus a count and a native `<details>` list (FR-006).
- `hours`: earliest to latest session of the window, with defaults for an empty grid.
- `selected_day: 1..=7` for phones (FR-007), from `?day=` or school-today.
- `week: Option<WeekNav>` for dated grids: previous, next and current week links (FR-004).

### Register office view (`web/office/attendance/registers.rs`)

- `state`: `NotStarted { teacher }` | `InProgress { teacher }` | `Sent { by, at }` (FR-011, FR-013).
- `counts`: per attendance state plus not recorded; provisional while not sent.
- `rows`: pupil (link), effective state, recorded time (labelled as recorded), latest correction
  reason, correction sheet id.
- `history`: pupil, before → after, who, when, reason (FR-014).

### Timetables page (`web/office/timetable.rs`)

- `in_force: Option<VersionCard>` with name, since, weekly session count, group count, preview
  `WeekGrid` (undated, each day from the version in force that day) (FR-025).
- `preparing: Vec<DraftCard>` with source label (copy of X | blank), intended start, preview link
  (FR-026).
- `scheduled: Vec<PeriodItem>` grouped by academic year, ordered by start date (FR-027).
- `past: Vec<VersionRow>` and the publication-log link, folded (FR-030).
- `create`: the create form state, `clone_from_id` defaulting to the version in force; `open` when
  re-rendered after a refusal (FR-028, X1).

Classification uses the school-local date and half-open ranges, matching
`migrations/0026_desired_sessions.sql:44–55` (special before regular, then latest start).

### People directory (`web/admin/people.rs`)

- `PersonRow`: names (Arabic, Latin), relation(s), `access: Linked | Invited | NoAccount(reason)`,
  `email: Visible(Option<String>) | Hidden`, form of address, edit link (FR-031, FR-032).
- `facets`: counts per filter (FR-033); `filter`, `q`, `cursor` kept on every link and form
  (FR-036).
- `PersonEdit`: email, form of address, `has_account` (drives the sign-in note, FR-035), errors,
  return context.

### Header action (`templates/components/navigation.html`)

- Existing `HeaderAction` (href, icon, label) plus an optional `labelled` flag rendering the word
  next to the icon (X5). Sheets: existing `feedback::sheet` with an `action` variant and an `open`
  flag (X1).

## Combined person update (`crates/app/src/people.rs`)

`update_contact(request, person_id, email: Option<String>, form_of_address: Option<String>)`:
validate both, require `ManagePeople` and, for a guardian's email, the existing contact-visibility
rule; write both in the request transaction, emit the existing audit events, commit once. A failure
leaves both unchanged (FR-034). The existing single-field functions stay for their current callers.

## Demo seed (`tools/seed/src/demo/`)

- `school.rs`: the Arabic programme teaches on Saturday (a weekly rest day).
- `timetable.rs`: one Saturday slot of "العربية للمبتدئين" taught by Amina Bouzid.
- `people.rs`: a demo guardian's child enrolled in that group.
- `attendance.rs`: `group_days` no longer assumes five days; existing register fixtures kept.
