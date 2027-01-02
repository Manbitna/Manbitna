# Implementation Plan: Paper sheets page

**Branch**: `068-paper-sheets-page` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

## Summary

Rebuild the two web pages (`/{role}/office/sheets` and `/check-in`) from shipped parts: the list component,
`<dialog>`, htmx, the timetable week control. Server rendered, one new read-only web route (print preview),
a few lines of script for the hand scanner. Phones only swap their week choice.

## Technical Context

**Language/Version**: Rust (Workers, wasm32), Askama, htmx; Kotlin (Compose); Swift (SwiftUI)

**Primary Dependencies**: none new

**Storage**: none new ([data-model.md](data-model.md)); one new read query for the teachers tab

**Testing**: `cargo test -p app --test paper`, `-p i18n`, Playwright, Android and iPhone paper tests

**Performance Goals**: 10 ms CPU and 50 subrequests per request; 30 KB compressed JavaScript per page

**Constraints**: Arabic RTL first; CSP allows no inline style

**Scale/Scope**: 2 web pages, 1 dialog shared with the teacher page, 1 sheet on each phone

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | Pass: all strings in `locales/`, shipped mirrored icons |
| II One school | Pass: every query keeps the request context; preview gets a cross-school test |
| III Access | Pass: preview asks `ManagePaper`, with refusal tests for teacher and finance |
| IV History | Pass: nothing recorded differently |
| V Money | Not touched |
| VI Per school | Pass with the existing shortcut: `week_of` starts on Sunday (061) |
| VII Phone first | Pass: narrow web and both apps covered |
| VIII Simplicity | Pass: no new dependency, service or table |

Communications: no new notification. Re-checked after design: unchanged.

## Project Structure

```text
specs/068-paper-sheets-page/  plan.md research.md data-model.md contracts/ui.md quickstart.md

crates/app/src/paper/web.rs          list views, filters, teachers tab, preview route, check-in header
crates/app/src/paper/print.rs        preview: pages and teachers with no numbered sheet
crates/app/templates/paper/          list.html, check_in.html, _print_dialog.html (new), _way.html (removed)
crates/app/templates/office/staff_detail.html   use the shared dialog
static/css/components/               dialog options, hero progress
static/js/sheet-entry.js             hand scanner capture
android/.../paper/PaperScreen.kt     week control
ios/Manbitna/Pages/Paper/            week control
crates/db/src/paper.rs               group labels of each teacher
tests/access/tests/                  the new query stays within the school
locales/*.ftl, crates/app/tests/paper.rs, tests/e2e/, tools/seed (only if a view has no demo sheet)
```

## Complexity Tracking

No violations.

## Risk

The preview plans every chosen teacher's sheets, once per change in the dialog. The phones already do this;
check it against the budget with the demo school before release (see quickstart).
