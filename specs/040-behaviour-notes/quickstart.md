# Quickstart: validate behaviour notes (040)

Prerequisites: the Foundation phase (005 child-specific items, 037 «ملاحظات المعلّمين», 027/033
«يحتاج انتباهك») is merged; local Postgres and the devserver run as in the repository README; demo seed
re-applied (its `VERSION` was bumped).

## Automated

```bash
cargo test -p domain behaviour
cargo test -p db behaviour
cargo test -p access-tests --test access -- behaviour_notes::
cargo test -p access-tests --test access -- request_context:: demo_template::
cargo test -p app --test behaviour_notes --test behaviour_notes_api --test mcp --test demo_mailbox --test log_privacy
cargo run -p tokens -- parity
```

Android and iPhone: the feature's unit and snapshot tests (Paparazzi; XCTest) run in CI with the rest of
the apps.

## By hand, demo school (fictional data)

1. **Register note (US1).** As أمينة بوزيد on a phone-sized browser, open today's register of الثانية أ,
   tap «ملاحظة» on a row, pick «إشادة» and «ساعد زميله», choose «أولياء الأمور فقط», check the preview,
   send. Expect: back on the same row, toast, count 1 on the button, unsent marks untouched. Repeat in
   airplane mode on Android: the note waits with the register and arrives once.
2. **Guardian (US2).** Switch to that pupil's guardian. Expect: the demo mailbox shows a push
   «لديك تنبيه جديد من {اسم المدرسة}.» with no name; Home shows the card; the child's page lists the note under
   «ملاحظات المعلّمين»; nothing in «الرسائل». Acknowledge, reply privately; the teacher sees both.
3. **Direction (US3).** As نبيلة حداد, send an incident to the direction first as the teacher. Expect a card
   in «يحتاج انتباهك» and an unread badge on «ملاحظات السلوك». Acknowledge, forward with a word, set a
   follow-up for today (second card), call a guardian and record «لم يرد».
4. **Several pupils (US4).** On «مجموعاتي ← الثانية أ» tick a boy and a girl, one praise with two motives.
   Expect two notes; each family's preview and copy is worded for its own child and names no one else.
5. **Correct and withdraw (US5).** Correct an unacknowledged note: «تصحيح مهم» on the guardian side. After
   acknowledgement the teacher sees no correct or withdraw action. Withdraw one opened and one unopened
   note as the director: one quiet line, and nothing.
6. **History and export (US6).** Check «ملاحظاتي» states and the student «السلوك» tab with term counts. Export
   CSV as the director; an audit row lists the note ids, no text. An administrator sees no notes.
7. **MCP.** From an MCP client on the demo copy, list notes and forward one; the client asks for
   confirmation (destructive hint); the push lands in the demo mailbox.

## Not verifiable locally

Arabic copy review; SC-001 on a physical low-end Android phone and the oldest iPhone; real FCM and APNs;
CPU time against the real Workers limit (staging only).
