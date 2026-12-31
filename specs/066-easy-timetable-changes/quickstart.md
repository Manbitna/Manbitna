# Quickstart: checking 066

## Before

- PostgreSQL running, `DATABASE_URL_OWNER` set, `MANBITNA_REQUIRE_DB=1`. Set `MANBITNA_TEST_TEMPLATE` as CI does, or the
  access suite takes over 20 minutes.
- The demo build for the screens. Its notices go to the demo mailbox.

## Automated

```bash
cargo test -p domain timetable
cargo test -p access-tests --test access -- timetable_changes:: reconcile:: desired_sessions_diff:: timetable_constraints:: session_changes::
cargo test -p access-tests --test access -- request_context:: demo_functions:: demo_template:: budget::
cargo test -p app --test week_tables_013 --test mcp --test spotlight_web
cargo test -p app --features demo --test demo_mailbox
cargo run -p tokens -- budget
cargo run -p tokens -- parity
```

## By hand

| # | Do | Expect | Covers |
|---|---|---|---|
| V1 | Director, «الجدول», drag a lesson to a green time, keep «هذه المرة فقط», confirm | Only this week changes; toast with «تراجع» | Story 1, FR-008, FR-012 |
| V2 | The same with «كل أسبوع» | All later weeks change, past ones do not, «النسخ والمسوّدات» has nothing new | FR-016, FR-020 |
| V3 | Prepare a new regular timetable, then do V2 on another lesson | The change is made; the window says the prepared one changed too | FR-018 |
| V4 | Wednesday: move Thursday's lesson to Monday, every week | This Thursday stays; next week has Monday only | FR-016, R3 |
| V5 | Move one lesson once, then the same lesson every week to another day, keep the single change | That week has one lesson, where the single change put it | FR-017, R4 |
| V6 | Drag, press Escape, release | Nothing changed, no request sent | FR-009 |
| V7 | Two browsers on one lesson; confirm in both | The second sees what changed and nothing is saved | FR-025, FR-049 |
| V8 | Do V1 with the keyboard only, then on both phones | Same result and words | FR-009, FR-045 |
| V9 | Change a lesson of a linked child, undo within five minutes | Demo mailbox empty | FR-030, SC-005 |
| V10 | The same without undo | One push line with old and new time; card on Home; nothing in «الرسائل» | FR-032, FR-033 |
| V11 | Move the clock two days on, then to the day before the lesson, then past it | Card gone, back, gone for good | FR-032a, SC-010 |
| V12 | Tap «فهمت» on one device | Gone on the other; the mark stays in the timetable | FR-032a, FR-032c |
| V13 | Spotlight «حصة إضافية الثالثة أ الأربعاء 09:15» | Window filled in, no «متى؟», families always told | FR-027, FR-043 |
| V14 | Prepare Ramadan, change all the hours in one window, undo one line, publish | Lessons follow; the regular timetable returns after the last day | Story 5 |
| V15 | Teacher, guardian and another school's director open the links of V1 | The usual refusal | FR-048 |
| V16 | V1 and V2 in the second fixture school | Its own days, hours and time zone | FR-051 |

## With people

Two or three office staff, no help: «انقل هذه الحصة إلى الخميس، نهائيًا». Measure the time. Target: under a minute (SC-001).
