# Quickstart: validate 038

Prerequisites: the foundation (005 child-specific items, 037 categories, 027/033 «يحتاج انتباهك») is
merged; local devserver and demo school as in the repository README; fictional data only. Real push
needs a signed Android device and an Apple-signed iPhone (gate G3).

## Automated checks

```bash
cargo test -p domain presence
```
```bash
cargo test -p access-tests --test access -- presence::
```
```bash
cargo test -p app --test demo_mailbox
```
```bash
cargo test -p app --test log_privacy
```
```bash
cargo test -p app --test mcp
```
```bash
cargo run -p tokens -- parity
```

Expected: all pass. The access module covers teacher cannot send, teacher and finance officer see no
request or reason, unrelated guardian 404, ended link, other school, calling needs
`contact_visibility`, non-office follow-up owner gets nothing, MCP omits urgent reasons (SC-005,
SC-006). Android and iOS suites run per their READMEs.

## Demo walkthrough (story of spec.md, Sunday 20 December 2026, 10:05)

1. As نبيلة حداد (director), open «حصص اليوم», cancel «الأولى أ». The confirmation shows the option
   ticked, 18 pupils, the guardians without the app, and two pupils excluded for another session.
   Confirm with the waiting place empty. Expect: the guardian text says «مكتب الإدارة»; the row shows
   «ملغاة» and «ردود الأولياء 0/18»; the strip and rail badge appear.
2. As لينا عمراني (guardian, phone): the push reads «طلب عاجل: نرجو حضوركم إلى {اسم المدرسة}» with no name;
   tapping opens the detail, not «الرسائل». Answer «أنا قادمة · 30 د». Expect: Home card pinned with
   the answer; زكرياء sees «لينا: قادمة · خلال 30 د».
3. As the director, open آدم خليفي, send an urgent request with «حالة صحية طارئة». As زينب خليفي, open
   without answering. Wait the 10-minute delay on the devserver (the delayed queue message fires). Expect: سمير بوشامة gets the escalation
   push and the escalated card first in «يحتاج انتباهك»; the card shows no reason.
4. As سمير بوشامة, call the mother from the card, record «تم الرد», then «سُلِّم» to زينب خليفي.
   Expect: history lists every step with actor and time; the guardian card leaves; the request moves
   to «السابقة» on the child's page.
5. Print the group collection list. Expect: no reason on the page; `printed` in the history.
6. As a teacher, open آدم's record and «حصص اليوم». Expect: no banner, strip, badge or reason.
7. Send a non-urgent meeting to لينا with three slots and reply-by Monday; pick Tuesday on the phone.
   Expect: optional-category push «لديك تنبيه جديد من {اسم المدرسة}.»; the chosen slot on tracking.
8. Open the demo mailbox. Expect: every push above is there, none sent externally.
9. Repeat 1–3 in the second fixture school with an escalation delay of 5 minutes (SC-008).

## Cancelling a session from anywhere (2026-12-22 amendment)

1. As نبيلة حداد, open the week of «الأولى أ», open a session tomorrow, «إلغاء الحصة». Expect: no option to
   call the guardians, the notice ticked, no reason chosen. Choose «ظرف في المدرسة» and confirm. Expect: the
   session's page with «ملغاة»; the notice, without the reason, in the demo mailbox.
2. Do the same from «حصص اليوم», «البحث في الحصص», the published weekly timetable (it asks the date), the
   session page and Spotlight («إلغاء حصة الأولى أ غدًا»). Expect: the same confirmation, at most two taps to
   reach it.
3. Set the clock 25 minutes before a session, then three hours before. Expect: calling the guardians ticked,
   then unticked. Confirm the first: guardians of included pupils get the request only.
4. Cancel a session today without calling, open it again, «اطلب حضور الأولياء». Expect: group tracking.
5. As أمينة بوزيد, cancel a session starting in 30 minutes from «جدولي». Expect: the page says the office will
   be alerted; the director has an urgent card with «اطلب حضور الأولياء».
6. As أمينة بوزيد, open the cancel address of a colleague's session and of one that has started. Expect: refused.
7. As the director, restore the session of step 1. Expect: families told once that it takes place.
8. Cancel, from the timetable, a session whose teacher has a confirmed absence. Expect: «غياب المعلّم» chosen;
   the cover desk shows it decided.

```bash
cargo test -p access-tests --test access -- session_cancel::
```

## Manual gates

- G1: Arabic-speaking school user reviews every new string.
- G2: retention period and the medical-label limit confirmed before real data.
- G3: real-device check of channel, time-sensitive delivery and unlock-required quick replies.
- G4: staging measurement of the group confirm (40 pupils), the escalation consumer and queue operations.
