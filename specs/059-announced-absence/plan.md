# Implementation Plan: Announced absence

**Branch**: `059-announced-absence` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

## Summary

One insert-only table holds every version of a report. A view gives the active ones. Registers read a
yes or no through one SQL function; the office and verified guardians read the rest through row-level
security. The absent list, the menu count and Home reuse 004 FR-031's rule with one more condition.

## Technical Context

**Language/Version**: Rust (Workers, Askama + htmx), Kotlin/Compose, Swift/SwiftUI
**Primary Dependencies**: none new
**Storage**: PostgreSQL, migrations `0138_pupil_absence_notices.sql` and `0139_pupil_absence_alerts.sql`
**Testing**: domain unit tests, access module `pupil_absence_notices` (rules, access, pages, lists, log), app tests `mcp` and `demo_mailbox`
**Constraints**: no extra round trip on a register read; the register page stays within its 30 KB

## Constitution Check

| Principle | How it is met |
|---|---|
| I Arabic first | Fluent catalogue, Arabic written first; days in the school's date form |
| II One tenant | `school_id`, tenant RLS, isolation test |
| III Access | `ReadPupilAbsenceNotice` and `AnnouncePupilAbsence`: office, or a verified current link. The same rule in a restrictive RLS policy, so a teacher's connection cannot read the table |
| IV History | `SELECT, INSERT` only; each change is a version and an audit event. The one update is the erasure of a reason by the daily job, which a trigger limits to that |
| V Money | Not touched |
| VI Per school | School day, dates and digits from the school |
| VII Phone-first | Three taps from Home; push to the office assessed in the spec |
| VIII Simplicity | No approval step, no new dependency; the announced view is part of the existing list |

Passes before and after design.

## Decisions

- **Retention is implemented**: the daily job `pupil_absence.retention` sets the reason of old versions to null (FR-017).
- **The absent list never carries the reason**, for anyone: it also feeds the print and an assistant tool. The office reads the reason on the pupil's page.
- **The announced view answers in its own field** (`announced`) of `AbsentPupilPage`, with `items` empty, because these rows may have no mark and installed apps require one.
- **Home uses its own field** (`announcedAbsences`), because installed apps read an unknown `info` id as a contract.
- **A refused request is logged without its body** on these routes (032 FR-040 keeps what was sent, which would hold the reason).
- **Deferred**: converting «غائب» to «غياب بعذر» from the list. The correction of the register does it already (004 FR-025).

## Project Structure

```text
migrations/0138_pupil_absence_notices.sql   table, view, policies, erasure guard, two functions
migrations/0139_pupil_absence_alerts.sql    staff alert and notification center kinds
crates/domain/src/pupil_absence.rs          days, change and cancel rules
crates/db/src/pupil_absences.rs             reads, writes, office list, count, retention
crates/app/src/pupil_absences.rs            words and JSON shared by web and API
crates/app/src/api/pupil_absences.rs        JSON API
crates/app/src/web/pupil_absences.rs        the page of a child's reports
tools/seed/src/demo/pupil_absences.rs       demo reports
```

Documents: [data-model.md](data-model.md), [contracts/openapi.yaml](contracts/openapi.yaml), [contracts/screens.md](contracts/screens.md), [tasks.md](tasks.md).
