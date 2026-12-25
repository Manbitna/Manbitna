# Implementation Plan: Pupil and teacher record pages

**Spec**: [spec.md](spec.md) · **Date**: 2026-12-24

## Summary

Layout work on both apps and the web, plus two write calls the apps did not use yet. No schema, API,
permission, demo-data or dependency change.

## Constitution check

Arabic first and RTL; strings through the localisation files; access unchanged and still enforced by
the existing endpoints (re-checked on each write); no history rewritten; Android and iPhone change
together (017 FR-003). Pass.

## Design

**Week logic** (one small pure unit per platform, each with a test): windows are
(weekday, start minute, end minute). Operations: add, move an edge, remove, copy to days. After an
edit, windows of one day that overlap or touch merge. Drags snap to 30 minutes; minimum length 30.
Untouched saved minutes are kept. Visible range 07:00–20:00, stretched to fit.

**Android**
- `MbRecordPage`: one scrolling column (band, tabs, content) with a bar overlaid once the band has
  left the screen. The band's top row holds back, photo and actions.
- `MbWeekAvailability`: the week grid; long press then drag to add, handles to resize, a panel for
  the selected block with time fields, copy and delete, and an add button.
- `SchedulingApi.updateStaff`; edit sheet on the teacher screen.
- Record routes get horizontal-only insets so the band reaches under the status bar.

**iPhone**: the same three pieces in SwiftUI (`MbRecordPage`, `MbWeekAvailability`), system navigation
bar hidden on these two pages, `updateStaff` and `setStaffContact` in the scheduling service.

**Web**
- Teacher: facts in the page header area, edit dialog holding the change and phone forms (start date
  field while future), end dialog unchanged. `static/js/availability.js` draws the week over the
  existing availability form, which stays as the keyboard and no-script path.
- Pupil: the overview tab gets a follow-up links column beside the details.

## Risks

- Drag against scroll on phones: drawing starts only after a press and hold.
- Band collapse and pull to refresh share the scroll view: the bar is an overlay, nothing resizes.
