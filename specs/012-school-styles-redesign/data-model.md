# Data Model: School Styles Redesign (012)

012 adds two stored values and reshapes one catalog file. Everything else on the new screens is
read from data features 001 to 005 already store (research R7).

## Catalog (shared configuration, `design/catalog.json`)

Validated by `specs/009-design-system/contracts/tokens.schema.json`, extended in
[contracts/catalog-styles.md](contracts/catalog-styles.md).

### Style (new)

| Field | Type | Rules |
|---|---|---|
| `id` | string | `waha` or `daftar`; never removed once offered (stability check) |
| `name_ar`, `name_en` | string | shown in the settings picker |
| `status` | `offered` \| `preview` | `daftar` stays `preview` until US7 ships; only `offered` styles are selectable |
| `neutrals.{light,dark}` | colour map | `bg`, `surface`, `raised`, `sunken`, `fg`, `fg2`, `stone`, `line`, `line_strong`, `rail`, `on_rail`; each pair passes the neutral contrast checks |
| `radius` | px map | `control`, `card`, `panel`, `sheet`, `pill` |
| `shadow` | map | `card`, `raised`: CSS value and Compose elevation (dp) |
| `density` | `comfortable` \| `compact` | scales the in-card space steps |
| `fonts` | map | `heading`, `ui`: typeface ids |
| `lattice_opacity.{light,dark}` | number 0–1 | 0 turns the header lattice off |

`default_style` = `waha`.

### Palette (re-tuned, ids unchanged)

`light.main`, `light.second` edited where needed; `dark.*` and `second_ui` stay derived.
`second` is the **accent** in 012 wording. Constraint (FR-010): for every style and mode, white
on `main` ≥ 4.5:1; derived `main_text` on every style surface ≥ 4.5:1; UI uses ≥ 3:1.

### Typeface (repurposed)

| Field | Type | Rules |
|---|---|---|
| `id` | string | `noto_kufi_arabic`, `ibm_plex_sans_arabic` |
| `family` | string | CSS / Compose family name |
| `files[]` | list | `{ weight: "400 700" \| "400" \| "600", web_file, android_file }` |

Coverage gate (`font.rs::sample_chars`) applies to every file. `readex_pro` and `rubik` leave the
catalog; the stability check is told this removal is deliberate (`--previous` exception recorded
in the 012 change).

## School appearance (database)

Unchanged in the Waha milestone (research R13, R14): `schools.typeface` stays, is read as an
opaque string and ignored; every school renders `DEFAULT_STYLE` (`waha`).

Daftar milestone (US7): `schools.style text NOT NULL DEFAULT 'waha' CHECK (style IN
('waha','daftar'))` in migration `0058`, added to `app.actor`, `begin_request`,
`invitation_preview`, the settings update (column grant + audit diff) and `/m/{id}/context`. A
school's style changes only through the director's settings update, audited like the palette.

## Person form of address (database)

`persons.form_of_address text NULL CHECK (form_of_address IN ('f','m'))`, migration `0057`, added
to the `persons` UPDATE column grant, and carried on `app.actor` / `begin_request` and in
`/m/{id}/context` as optional `person.form_of_address` (research R18). Set on person
create/edit by roles that may already edit that person; read wherever a person's role title is
rendered. `NULL` renders masculine forms (FR-019). Not shown to other users as a field; it only
changes wording. Students keep `students.sex` (002); a student's title wording reads that.

## Demo seed (fictional)

- Demo school palette `sidr`, style `waha`.
- Each demo adult gets `form_of_address` matching their fictional first name (the seed's name
  tables carry it).
- Attendance: for every session of the visit day that ended before the visit time, a submitted
  register with a realistic mix; earlier days keep some outstanding registers.
- Inbox: latest notice opened by most, not all, demo families.
- Staff: at least one contract ending within 120 days of the visit.
- `tests/access/tests/demo_template.rs` covers the new values.

## View models (no storage)

- **DirectorHome**: greeting, decisions (`outstanding_registers`, `enrolment_requests`,
  `uncovered_sessions`, optional `overdue_families`, `notice_unread_families`,
  `contracts_ending`), `today_marks {present, absent, late, excused, expected}`, `timeline[]`,
  `groups[] {name, teacher, enrolled, capacity}`.
- **TeacherHome**: `next_session`, `registers_due[]`, `unread_notices`.
- **GuardianHome**: `children[]` (switcher), `selected {today_mark, arrival_session, week[5],
  next_day_sessions[], notices[], fees?}`, `school_phone?`.
- **RegisterView**: `progress {marked, total, per_state}`, `rows[]` ordered unmarked → absent →
  late → excused → present.
- **ListSummary**: up to four `{label_key, count, href}`.
