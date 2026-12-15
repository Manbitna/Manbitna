# Quickstart: validate the office redesign and card attendance

Fictional data only. The reference school and day are in [screens.md](screens.md#reference-day).

## Prerequisites

```bash
cargo run -p seed -- demo-template     # demo school incl. entrance cards and a reception persona
cargo test -p domain -p db -p app
cargo test -p access-tests --test access -- entrance_scan::
cargo run -p tokens -- parity          # Android and iPhone screens match
npx playwright test tests/e2e/redesign tests/e2e/budget.spec.ts
```

## Scenarios

| # | Scenario | Expected |
|---|---|---|
| 1 | Home → late registers → open oldest → back (US1) | Count 4 on Home, Today, list; same lesson opens the same page from every view; filters and scroll restored |
| 2 | Submit last overdue register | Count disappears, all-done message. Reminder alone leaves count |
| 3 | Mark one absent, one late, fill rest, undo, refill, review, submit, correct (US2) | Counts agree; history shows original, change, reason, actor, time |
| 4 | Entrance scan, one eligible register (US3.1) | Present mark, pupil, group, room shown; scanner ready |
| 5 | Entrance scan, two eligible; dismiss, repeat, choose (US3.2) | No change on dismiss; only chosen register changes |
| 6 | Session scanner with card of another group (US3.3) | Refused, no name, no register switch |
| 7 | Same card from two devices at once (US3.4) | One mark, one arrival alert |
| 8 | Reception persona with scan-only grant (US3.5) | Scans work; roster, corrections, contacts, finance routes 404 |
| 9 | Revoke grant while camera open | Next scan `not_authorised`; camera stops |
| 10 | Offline | Scan refused with explanation; manual draft still saves |
| 11 | Second school fixture | No cross-school card, session or recent entry visible |
| 12 | RTL, 200% zoom, keyboard, narrow phone for all 11 views (SC-005) | No clipped actions; focus moves to new heading |
| 13 | Camera on web (Chrome, Safari), Android phone, iPhone | Recognition and result within 2 s on 19 of 20 single matches (SC-003) |

Scenarios 12 and 13 need a real browser and real devices. Record anything not run.
