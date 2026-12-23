# 045 · Spotlight surface (amends 044)

Approved by the founder, 2026-12-23, layout A. Open `/design/mockups/045-spotlight-surface/` on the repository server.

## What already exists

044 already focuses the field on opening, shows suggested tasks with no query (FR-011) and reranks by
words typed (FR-010). This mockup only changes the phone surface.

## Defect found in the founder's recording (iPhone)

The keyboard closes and reopens while the results are scrolled. Cause: the field sits inside the
scrolling `LazyVStack` and takes focus in `onAppear` (`SearchViews.swift`, `Inputs.swift`), while the
scroll view dismisses the keyboard interactively. Scrolling the field off screen and back focuses it
again. Android already keeps the field outside its list. Fix under 044 FR-003 with a test, whatever
is decided below.

## Screens drawn

Full-screen search on iPhone and Android (open, typing, scrolled), narrow web sheet, desktop dialog,
director and teacher. Entry points are unchanged (044 FR-001).

## Round 1 feedback (founder)

- "Think about actions": best hit carries three actions plus «المزيد»; action list per record; action
  first then pick the pupil (chip in the field); action and name typed together; every row opens the
  existing form, nothing saves (044 FR-005, FR-009, FR-014).
- "Avoid the top app bar": decided, founder, round 1. No title bar or tab bar. A × beside the field
  steps back; the system back gesture and swipe down (web sheet) dismiss.

## Decided, founder, round 3

Field above the keyboard (A). Suggestion tiles then list, no tab bar or app bar, actions as drawn.
Both apps match (017 FR-003). Specified in `specs/044-spotlight/spec.md`.

## Open

Nothing.

Decided, founder: search combines all roles in the current school, so it shows no school or role
line. Entries from another role are labelled (044 FR-023, constitution 1.12.0). Not drawn here.

Decided, founder: pull-down and tap on empty space also close search.
