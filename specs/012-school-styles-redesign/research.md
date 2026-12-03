# Research: School Styles Redesign (012)

Phase 0 decisions. Each entry: decision, rationale, alternatives. File references are to the
tree at commit `3c0ad3e`.

## R1. A style is a new dimension of the existing token catalog

**Decision**: Add `styles[]` and `default_style` to `design/catalog.json` (schema
`specs/009-design-system/contracts/tokens.schema.json`, extended under 012). A style carries:
`id` (`waha`, `daftar`), `name_ar`/`name_en`, `status` (`offered` / `preview`), neutral colour
overrides as light/dark pairs (`bg`, `surface`, `raised`, `sunken`, `fg`, `fg2`, `stone`, `line`,
`line_strong`, `rail`, `on_rail`), `radius` (`control`, `card`, `panel`, `sheet`), `shadow`
(`card`, `raised`) as CSS-ready strings with a Compose elevation equivalent, `density`
(`comfortable` / `compact`, which scales the space steps used inside cards and rows), and
`fonts` (`heading`, `ui`) referencing `typefaces[]` ids. `typefaces[]` is repurposed to hold
`noto_kufi_arabic` and `ibm_plex_sans_arabic`. The tokens tool (`tools/tokens`) emits:

- CSS: one `:root[data-style="<id>"]` block per style for neutrals, radius, shadow, fonts and
  density, plus dark-mode and print variants carrying the same attribute so they keep winning
  over the generic `:root` dark block (today's dark block is `(0,2,0)`, `gen_css.rs:151-167`).
- Kotlin (`Tokens.kt`): an `MbStyle` enum and per-style `Neutrals`, `Radius`, `Elevation` and
  font family references, alongside the existing palette tables.
- Rust (`crates/design/src/generated.rs`): a `Style` enum with `DEFAULT_STYLE`, replacing
  `Typeface`/`DEFAULT_TYPEFACE`.

**Rationale**: Palettes stay independent of styles (one `main_text` per palette and mode, derived
against every style's surfaces in `derive.rs::roles_on`), so the matrix is 8 palettes × 2 styles ×
2 modes checked by one loop in `check.rs::check_palette` (FR-010, SC-004). One source feeds web and
Android (FR-007). Daftar becomes a data entry plus a handful of component variants (US7).

**Alternatives**: separate CSS files per style (two bundles to keep under the 25 KB CSS budget,
duplicated components); a style × palette cross product of derived colours (64 derived sets,
nothing gained because main colours do not change between styles).

## R2. Typefaces: Noto Kufi Arabic (variable) + IBM Plex Sans Arabic (two static weights)

**Decision**: Ship `noto-kufi-arabic.woff2` instanced to `wght 400–700` and subset with the
existing range list (`tools/fonts/subset.sh`), and IBM Plex Sans Arabic at **400 and 600 only**
(no variable build exists; 500 is dropped, `body_strong` becomes 600). Measured on 2026-12-03 with
fontTools 4.69 and the current Unicode ranges:

| File | Web (woff2) | Android (ttf) |
|---|---|---|
| Noto Kufi Arabic VF 400–700 | 78 KB | 196 KB |
| IBM Plex Sans Arabic 400 | 40 KB | 122 KB |
| IBM Plex Sans Arabic 600 | 43 KB | 126 KB |

Every web file is under the 100 KB per-file budget (`budget.rs`); the Android total is 444 KB,
under the 700 KB cap in `subset.sh`. Both fonts cover Arabic, Arabic-Indic digits, Latin and
Latin-1, so `check.rs`'s coverage gate (`font.rs::sample_chars`) passes. Waha pages preload the
Plex 400 file only; Kufi and Plex 600 load with `font-display: swap` and a metric-matched system
fallback (`size-adjust` on a `local()` Arabic face) so late fonts do not shift layout (FR-039).
Daftar pages never request Kufi. `subset.sh` is rewritten for the new sources; source fonts and
both OFL licences live in `design/fonts/`.

**Rationale**: Matches the approved Waha reference; stays inside existing budgets without raising
any limit. The schema and `base.html` assumption "one file per typeface" becomes "one file per
typeface weight file", modelled as `files[]` with a weight range each.

**Alternatives**: Plex 400/500/600 (+44 KB web, +129 KB Android for a weight the scale does not
need); Readex Pro as UI face (rejected by the founder's choice of Waha's look); Noto Sans Arabic
(no Latin, would fail the coverage gate).

## R3. The lattice is an accent-coloured SVG mask, not an image per palette

**Decision**: The eight-point star lattice is one SVG tile (56 × 56, from the approved mockup)
used as a CSS `mask-image` on a `::before` layer whose `background-color` is
`var(--mb-second)` (the palette accent) at a style-defined opacity (`--mb-lattice-opacity`,
Waha 0.22 light / 0.16 dark, Daftar 0 = off), faded toward the inline end with a gradient mask.
The tile ships as `static/img/lattice.svg` (same-origin, CSP-safe; no `data:` URL needed). On
Android it is a vector drawable tinted with the accent and drawn behind header content.

**Rationale**: FR-004 asks for the lattice in the school's accent; a mask lets one asset take any
palette's accent. The founder singled out "the golden pattern inside the green" as the signature.
The approved mockup draws it white at 12 %; drawing it in the accent at a slightly higher opacity
gives the gold-on-green look described and is reviewed on the `/design` reference before the
fan-out.

**Alternatives**: eight pre-coloured SVGs (asset per palette, breaks "one source"); inline SVG in
each header (bytes on every page, harder to theme).

## R4. Palette re-tuning edits only the light source colours

**Decision**: Re-tune by editing `light.main` and `light.second` in `catalog.json`; `dark.*` and
`second_ui` stay derived (`check.rs::check_derived_current` locks them to `derive.rs` output).
السدر moves to the Waha reference: main `#0F5A50`, accent `#C4913A`. Other palettes keep their
values unless the new Waha surfaces (warm paper `#F6F2EA`, cards `#FFFDF9`) push a contrast pair
under FR-010; the tokens check reports any failure and the value is nudged in the same change.
Palette ids never change (stability check with `--previous`), so schools keep their choice.

**Rationale**: Smallest change that satisfies FR-008 to FR-010 with the existing derivation and
checks.

**Alternatives**: re-deriving dark values by hand (fights the derive check); renaming palettes
(breaks stored school choices).

## R5. Manbitna's own screens use Waha with an ink palette

**Decision**: Outside a school (`data-palette` absent) the generator's ink roles stay, with only
the accent role mapped to Waha sand `#C9B48A` instead of ink (`derive.rs::resolve_ink`), so the
entrance and sign-in carry the lattice in sand over ink (FR-012). The Manbitna mark itself stays
ink, as constitution VI requires; sand appears only in the decorative lattice.

**Rationale**: Keeps 009's rule that Manbitna's own surfaces are uncoloured while giving them the
same warmth as schools.

**Alternatives**: a hidden "manbitna" palette in the catalog (would appear in pickers and stability
checks).

## R6. Navigation gains sections; children leave the nav

**Decision**: Add a `section` field to `nav.rs::Def` (`None`, `Today`, `Community`, `Admin`) and
group `NavView.side` into labelled sections in FR-015 order: الرئيسية and صندوق الرسائل unsectioned;
اليوم والتخطيط (today, timetables, calendar); المجتمع المدرسي (students, groups, staff, people);
الإدارة (tuition, pay when built, settings). `BAR_MAX` stays 5 (four entries plus "more").
`Shell::with_children` and the guardian child entries (`nav.rs:128-145`) are removed; the child
switcher becomes part of the guardian page header. The tests that pin the old order
(`nav.rs:265-279`, `374-391`, `crates/app/tests/navigation_us1.rs:262`, `nav.rs:316`) are updated
in the same change. The search box sits in `.app-rail` under the school header; the person and
role move to the rail foot (FR-014).

**Rationale**: Smallest change to the single nav table that already filters by `domain::can`.

**Alternatives**: a second nav table for sections (two sources of truth).

## R7. Home summaries: reuse existing reads, add three small aggregates

**Decision**: Director, administrator and finance homes reuse `homes.rs::sections` and the
existing reads (`absences::today_summary`, `registers::outstanding`, `reads::needs_teacher_count`,
`schedule::home_data`, `students::enrolment_queue`, group rows). Three reads are added in `db`:

- `registers::today_marks` — school-wide counts per mark (present, absent, late, excused) and
  expected pupils for today's sessions, one `FILTER` query over today's registers.
- `inbox::latest_notice_reach` — for the latest school-wide notice, recipient families and
  families who opened it, from existing receipt rows; only for roles that may already see
  `followup::recipient_status`.
- `staff::contracts_ending(within_days)` — staff rows whose `ends_on` falls within 120 days, from
  the same source as `staff::directory::list`.

Each runs inside the existing request transaction and access check of its source, so counts never
include data the viewer cannot read (FR-027). The director home stays within 5 round trips by
batching the counts that share a table into one statement; `tests/access/tests/budget.rs` gains a
director-home case. Guardian homes use `registers::family_attendance` (released marks only) and
`reads::family_week` for the selected child; the school phone comes from `Actor.school`.

**Rationale**: Every block in FR-021 to FR-023 is backed by data features 002 to 005 already
store; only the aggregation is new.

**Alternatives**: a materialised summary table (new data, invalidation work, violates FR-042).

## R8. Register: restyle the existing markup, keep every offline hook

**Decision**: Keep `register.html`'s form, radio names (`mark_{id}`) and the `data-mb-register`,
`data-student-row`, `data-mark-remaining` and `data-sync-indicator` hooks used by
`static/js/register.js` and `tests/e2e/attendance-offline.spec.ts`. Change only the markup around
them: progress card with per-state bar and counts, unmarked rows first (server-side order in
`registers.rs` roster), four labelled segment controls per row (FR-029). The service worker cache
name (`static/sw/register.js`, `mb-shell-v1`) is bumped because shell CSS is served cache-first.

**Rationale**: FR-030 (offline, sync, corrections unchanged) is guaranteed by not touching the JS
contract.

**Alternatives**: moving to component #14 (`components/attendance.html`, `attendance.js`) now,
which would change the offline contract mid-redesign.

## R9. Lists: one table component everywhere, summary numbers on top

**Decision**: Promote 011's `content::table` (`components/content.html:74`) to the only list
pattern and migrate `students/_rows.html`, `office/staff/_rows.html`, `office/groups.html` and
`admin/people.html` to it. A new `content::stat_row` macro renders up to four summary numbers
(FR-031) from counts the list handlers already compute or can compute in the list's own query
(`count(*) FILTER`).

**Rationale**: Three hand-copied list patterns are the main source of visual drift found in the
audit.

**Alternatives**: restyling each pattern separately (keeps the drift).

## R10. Global search composes the three existing searches

**Decision**: A new `GET /s/{slug}/{role}/search?q=` (htmx partial) calls
`db::search::students`, `guardian_directory` and `staff::directory::list` only when the actor
holds that search's existing permission (`ListStudents`, `SearchGuardians`,
`ViewStaffDirectory`), caps each at 5 results and links to the full directory. Staff search
stays name-only. Arabic normalisation is the existing one.

**Rationale**: FR-016 without a new index or permission.

**Alternatives**: a unified people index (new data and maintenance).

## R11. Gendered titles from a person's form of address

**Decision**: Add `persons.form_of_address` (`'f' | 'm'`, nullable) and pass it as the Fluent
`gender` argument to new `role-*` messages built on the existing `role-*-gendered` pattern
(`ar.ftl`), defaulting to masculine wording when unset (FR-019). `page.rs` builds `person_line`
with the gendered key. Staff and people forms gain the field. `tests/arch/tests/sex_usage.rs` is
left alone: form of address is not the student `sex` field and gets its own allow-list entry only
in the files that render titles.

**Rationale**: Grammatical agreement needs one stored bit per adult; students already have one.

**Alternatives**: neutral wording (Arabic role titles have no natural neutral form);
inferring from first names (unreliable, and the constitution forbids guessing personal data).

## R12. CSS stays inside the 25 KB budget

**Decision**: Restyle by editing the 19 sources in `static/css/components/` (concatenated into
`components.css` by `tokens`), replacing 009 values with style tokens rather than adding
parallel rules. Per-style differences live in `tokens.css` variables; components carry no
`[data-style]` selectors except for the two Daftar-only variants (dark rail, compact density),
added in the Daftar milestone. Current product CSS is about 18.9 KB gzip; the redesign budget is
the existing 25 KB.

**Rationale**: One component layer for both styles keeps SC-006 (same structure) cheap and the
budget intact.

**Alternatives**: a second component layer per style (doubles CSS).

## R13. Retire the typeface choice without breaking stored data or installed apps

**Decision**: Keep the `schools.typeface` column and every SQL function and API field that
returns it (`app.actor`, `begin_request`, `invitation_preview`, `/m/{id}/context`, 001's
`openapi.yaml`), because installed Android apps parse it as required. The value is ignored: Rust
reads it as an opaque string, the settings page and API stop offering or accepting changes to
it, and the generated `Typeface` enum is replaced by `Style`. Removing the column is left to a
later cleanup once no supported app version reads it.

**Rationale**: FR-011 says the stored choice is ignored, not deleted; this avoids an
`ALTER TYPE app.actor` across five function generations and an API break.

**Alternatives**: drop the column now (breaks installed apps and ~40 tests in one go).

## R14. The school's style is stored only when a second style is offered

**Decision**: While Waha is the only `offered` style, no `schools.style` column exists and every
school renders Waha (`DEFAULT_STYLE`). The Daftar milestone (US7) adds the column, the
`app.actor` field, the settings picker and the API field together.

**Rationale**: Storing a choice with one possible value is dead weight; deferring keeps the
foundations free of the `app.actor` type change and lets both implementation sessions start
sooner. Nothing built for Waha changes when the column arrives: layout already reads the style
from one place (`Layout.style`).

**Alternatives**: add the column now (touches the request-context type and every function
returning it before any school can choose).

## R15. Migrations for 012

**Decision**: 012 takes `0057`–`0059` and `migrations/demo/D004` (docs/SESSIONS.md hands out ranges
per build session; the highest used is `0056`). `0057` adds `persons.form_of_address` and extends
the `persons` UPDATE column grant; the import function `apply_import_chunk` is unchanged (imports
do not set it). The Daftar milestone uses `0058`.

## R16. Demo data that fills every home at any hour

**Decision**: In `tools/seed/src/demo/`: palette `sidr` (`school.rs`); attendance for every
session of the anchor week before the visit moment, generated by the copy step relative to the
visit time (the template stores registers for every anchor-week session with a `submitted_at`
offset; the copy keeps only those whose session ended before the copy's creation time and leaves
the rest unmarked), plus three outstanding registers on earlier days; the latest notice addressed
to all demo families with opened receipts for about four in five; one staff `ends_on` at anchor +
60 days; `form_of_address` for every demo adult from `names.rs` (`FEMALE_GIVEN` / `MALE_GIVEN`) and
the fixed persona specs in `people.rs`. `VERSION` in `demo/mod.rs` is bumped. `demo_template.rs`
gains value assertions for each (FR-043).

**Rationale**: The research found no anchor-week registers, a single-recipient notice and a
contract end date that sits 113 to 119 days out; the director home would show zeros.

**Alternatives**: computing "today" registers at request time (fake data in product code).

## R17. Android: reach the screens that already exist, then restyle

**Decision**: Mount `MbBottomBar` in `MainActivity`'s scaffold (it exists but is not mounted) and
route to the already-built but unreachable teacher home, `MyRegistersScreen`/`RegisterScreen`,
family week and child attendance screens, all backed by existing hand-written API clients
(`AttendanceApi`, `SchedulingApi`, `ManbitnaApi`). `MbTheme(style, palette, dark)` replaces the
typeface parameter; Paparazzi snapshot names move from `<palette>_<typeface>` to
`<palette>_<style>`. Director and office homes on Android keep their generic section cards in
this feature (the director works on desktop, SC-008).

**Rationale**: P1 phone journeys (US2, US3) need no new endpoint; the Android session can start as
soon as the tokens land, in parallel with the web.

**Alternatives**: a new home-summary endpoint first (blocks Android on server work).

## R18. How the signed-in person's form of address reaches every page and the app

**Decision**: Migration `0057` also adds `form_of_address` to the `app.actor` type and redefines
`begin_request` (latest definition in `0014`) to return it, so `page.rs` builds the gendered
`person_line` from the actor with no extra round trip. `/m/{id}/context` gains an optional
`person.form_of_address` field (additive; installed apps ignore it) documented in 001's
`openapi.yaml`, and Android reads it for its header and role titles. People lists that show other
persons' titles read the column in their existing query.

**Rationale**: Titles appear on every page; an extra query per request would spend one of the
five round trips. Unlike the style column (R14), this value exists from the first milestone, so
the type change is not deferred.

**Alternatives**: a separate per-request read (extra round trip); caching in the session cookie
(stale after an edit).
