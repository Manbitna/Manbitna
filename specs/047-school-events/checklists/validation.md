# 047 validation

Run on 2026-12-25 against a local devserver with fictional data.

## Quickstart walkthrough

| Surface | Checked in Arabic, right to left | Not checked |
|---|---|---|
| Web | List, activity page, published edit, change notice, cancel, remind, print of all and of a selection with numbers, register «في نشاط», direction notification and its link | |
| iPhone simulator | List, activity page, published edit form, cancel, print button, register «في نشاط», direction notification and its link | Guardian and supervisor screens in this run; push on a device |
| Android | Compiles and unit tests pass | No screen of milestone 5: no emulator was free |

T055 and T059 stay open until the Android screens are seen.

## Script and style size budgets

Not run locally. `tools/deploy/build-static.sh` fails here on an expired package registry token, so
the two budget tests fail before they measure anything. CI runs them.

## Differences from the plan

- Change and cancel notices use the existing alert path. There is no `activity.notify` consumer, and
  that value from migration 0098 is unused.
- An installed iPhone build whose notification types predate `activity_reply` may fail to decode the
  direction's notification list.
- The web pupil list prints through its own data view. The supervisors and details tabs no longer
  print.

## Gates

None is settled; each needs a person or a real environment.

| Gate | Question | State |
|---|---|---|
| G1 | A school user reviews the Arabic copy | Open |
| G2 | The founding school accepts an in-app answer as approval for an outing | Open |
| G3 | Push and deep links on a real Android phone and iPhone | Open |
| G4 | Staging CPU and subrequests when inviting 200 pupils | Open |
| G5 | Retention of guardian notes, which may hold health information, under Law 18-07, before real data | Open |
