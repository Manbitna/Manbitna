# Implementation Plan: School directories

**Feature**: [spec.md](spec.md)

**Date**: 2026-12-07

## Summary

Reuse the staff directory with a database filter for each listing. Preserve the existing staff
record URLs, and add an Administration entry with the same staff actions. Wire name links to the
existing profile routes. Render a dedicated, audited A4 print view for each applicable list.

## Technical Context

Rust/Askama and htmx, PostgreSQL, existing native scheduling API and Fluent. Extend the API with an
optional directory filter and optional teaching flag. Keep the unfiltered API for existing callers
and staff pickers. Use the existing print stylesheet and a small shared print view.

## Constitution Check

- Arabic RTL and translations use the shared catalog, school format, and HTML direction.
- The reads and audit insert run in the existing authenticated school transaction. Reuse the
  directory and student access policies. No person/contact/finance information enters audit changes.
- Existing records, permissions and effective dates are preserved. The new flag is a work
  designation only. Its value is audited on creation. Demo fixtures cover both lists.
- Android and iPhone use the same staff filter and creation flag. A4 printing uses the browser
  because it is an office-desk workflow and can use existing HTML and system printing. From
  2026-12-12 the phone apps open that printable page in the system share and print flow
  ([022](../022-phone-app-readiness/spec.md) FR-009).
- Each print request reads up to 100 results using existing paging and writes a single audit
  event. Use a second filtered batch if needed. No dependency, service, or new callable SQL function.
- Test separation before pagination, second-school and role denial, profile links and RTL print.

## Project Structure

- `crates/db/src/staff/`, `crates/app/src/{staff.rs,api/staff.rs,web,nav.rs}`, `migrations/`
- `crates/app/templates/{office,students,attendance}`, `static/css/print.css`, `static/js/`
- `android/app/`, `ios/Manbitna/`, `locales/`, `tools/seed/src/`, `tests/`

See [data model](data-model.md), [routes and API](contracts/directories.md) and
[validation](quickstart.md).

## Complexity Tracking

No exceptions.

## Print presentation amendment (2026-12-13)

Reuse the signed-in shell for the web preview and the existing document brand mark and table
styles for the paper. Keep the bearer HTML printable, preserve current access and audit checks,
and hide all shell chrome in print. Use the existing school logo path and palette with a fallback
mark; no schema, dependency, new personal data or additional external sender is needed. Verify
RTL, logo fallback, multipage table headings and print chrome, including both fixture schools and
the existing negative access cases. Receipt rendering remains governed by 009 and 006.
