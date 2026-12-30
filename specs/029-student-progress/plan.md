# Implementation plan — 029 student progress and Qur’an learning

Spec: [spec.md](spec.md) (amended 2026-12-16). Design reference:
[walkthrough](../../design/mockups/029-student-progress/index.html).

## Summary

Add memorization marks, repetitions, learning units, two Qur’an maps, homework, a progress
report, a group roster and certificates to the web app, for teachers, guardians, students and
office staff.

## Technical context

- Rust on Cloudflare Workers, Askama pages with htmx, Postgres. No new dependency and no new
  JavaScript beyond htmx attributes; a few lines only if the repetition counter needs them.
- The Warsh reference is static Rust data in `crates/domain/src/progress/warsh.rs`, generated once
  from the walkthrough’s tables. Maps are server-rendered SVG and swapped with htmx.
- Domain rules in `crates/domain/src/progress/`, SQL in `crates/db/src/progress/`, pages in
  `crates/app/src/web/{teacher,family,office}/progress*`, templates in
  `crates/app/templates/progress/`.
- Budgets: at most 10 ms CPU and 50 subrequests per request, target 5 database round trips. The
  roster computes every pupil in one query per source, never one per pupil.

## Constitution check (1.9.0)

| Principle | How this plan meets it |
|---|---|
| I Arabic first | All copy in Fluent (ar, en, fr). Maps and tables are RTL, numbers bidi-isolated, digit style per school. |
| II One school | `app.enable_tenant_rls` on every new table; isolation tests. |
| III Relationships | Guardian and student reads use existing relationships. Teacher reads and writes use `relationships::teacher::reaches_student`, which excludes cover. Negative tests in SC-009. |
| IV History | New tables grant only SELECT and INSERT. Corrections are new rows with actor, time and reason, and are audited. |
| V Money | Not touched. |
| VI Per school | Deduction is a school setting; terms, calendar, attendance mode and branding are read from the school. Second-school test (SC-010). |
| VII Phone first | Teacher recording and family pages work one-handed at 320 px. |
| VIII Simplicity | Allowed since 1.9.0. No new layer or dependency. |

**Apps (parity rule, amended 2026-12-19).** The owner deferred the apps on 2026-12-16 so the school could try
the grading rules on the web first. Slice 6 adds them read only (FR-031): one JSON API under
`/api/v1/m/{membershipId}/students/{studentId}/progress…` (`contracts/openapi.yaml`, handlers in
`crates/app/src/api/students/progress.rs`) that reuses the web's access check, periods, results and maps code and
returns the values already worded by the school's translator and digits, so the three surfaces cannot disagree.
The printout is the web's A4 document served under the API and handed to the system print sheet. Android
(`students/progress/`) and iPhone (`Pages/Student/Progress*`) add the same `StudentProgress` page in one change;
the juz ring is drawn by each page, not a catalogue component, so `tokens parity` stays green.

**Recording (amended 2026-12-29, issue #175).** Slice 7 adds the class sheet on the web and recording in the apps
(FR-032 to FR-037). The API writes call the functions the web forms call (`web/progress.rs`), so rules, messages and
audit are shared. The client id is the row’s own id: `db::progress` takes the lesson’s lock, looks the id up before
any other check and compares the content, so no table or migration is needed. The sheet reads the whole class with
one query per source. `domain::progress::next_passage` proposes the passage from the existing unit boundaries. The
progress push (037, 050 FR-011) comes from the triggers on the records, so it is the same for every way of recording
and a repeated send adds none.

**MCP (026).** Director progress actions are not added to the MCP server in this release.

**Gate:** passes. Arabic copy review and school review of the grading rules remain rollout gates,
as does Law 18-07 before real data.

## Complexity tracking

No new dependency. One large static table (480 eighth boundaries, 604 page starts) is compiled
into the Worker; check the bundle size in the maps slice.

## Slices

Each slice ends with its tests, demo data and Fluent copy, and is demonstrable alone.

1. **Recitations and repetitions** (US5): tables, policy actions, teacher entry and correction,
   read-only family and office lists, three results for the current month.
2. **Maps and learning units** (US8, US7): Warsh data, unit partitions, preference, two maps,
   passage dialog, extra practice.
3. **Report, roster and absences** (US1, US3, US6): periods and comparison, FR-011 day counting,
   deduction setting, roster filters, feedback note, printout.
4. **Homework** (US2): exercises, hand-ins, outstanding list, subject counts.
5. **Goals and recognition** (US4): targets, revision suggestion, five awards, certificate.
6. **Android and iPhone** (FR-031): the same pages, read only.
7. **Recording for a class and in the apps** (US9): repeatable writes, the web sheet, the write API, both apps.

## Structure

See [data-model.md](data-model.md), [contracts/web-routes.md](contracts/web-routes.md),
[research.md](research.md) and [quickstart.md](quickstart.md).

037 captures qualifying teacher-authored changes in the source transaction and resolves current guardians and exercise group enrolments from the queued window.
