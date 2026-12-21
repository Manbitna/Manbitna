# 038 · Guardian presence request: mockup notes

Mockups only. No spec, no code. Next step is `/speckit-specify` for 038, using the open questions below.

Open `index.html` in a browser (file:// works; serving the repo root over HTTP and `plannotator annotate --app`
both work). The page loads the product's own `static/css/tokens.css`, `base.css` and `components.css`, and each
screen is rendered inline in a box at its real width (1280 px desktop, 390 px phones), then scaled down. There are
no iframes, so text inside the screens can be selected and annotated. Presentation styles use an `x-` prefix so
they don't collide with product classes. The role switcher (All / Office / Guardian) and flow switcher
(Both / Urgent / Non-urgent) filter the sections. `?solo=N` shows screen N alone at 100% for review.
`overview.png` is the full page at 1640 px.

Fictional data from the demo school (`مدرسة النور النموذجية`, Sidr palette, Waha style). Names come from the
demo seed (إلياس عمراني, لينا عمراني, زكرياء عمراني, آدم خليفي, زينب خليفي, نبيلة حداد, سمير بوشامة, أمينة بوزيد…);
مراد خليفي is invented. Dashed gold outlines with a `038` pin mark what is new on an existing page.

## Story drawn

Sunday 20 December 2026, 10:05.

- Urgent, group: teacher أمينة بوزيد is absent. The office cancels «الأولى أ» (10:30–12:00) and asks the 18 pupils'
  guardians to come. لينا عمراني answers from her phone.
- Urgent, one student: آدم خليفي has a medical emergency. The mother opens the request but does not answer. After
  10 minutes the urgent follow-up owner (سمير بوشامة) is prompted to call, from his phone.
- Non-urgent: the director invites لينا عمراني to a meeting about Ilyes's memorisation; she picks a slot.

## Screens drawn

| # | Platform | Screen | Where it lives |
|---|---|---|---|
| 1 | Web, office | Student page, guardians tab | New first band action «طلب حضور وليّ الأمر», and «اطلب الحضور» + «اتصال» in a fixed column at the end of each guardian row, so they line up across rows (founder round 2). Running request shown as a banner. |
| 2 | Web, office | Today («حصص اليوم») | Urgent strip above the sessions table and rail badge on «حصص اليوم». Every row keeps one line: the cancelled «الأولى أ» shows only the «ملغاة» chip and one link, «ردود الأولياء 13/18». The cancellation reason and the full progress are on the tracking page (founder round 3). |
| 3 | Web, office | Cancel session confirmation (004) | One option on the existing `cover_cancel_confirm` page, ticked by default: ask the group's guardians to come. The waiting place is optional; left empty, guardians are told to come to the office, and the screen previews the message as guardians will read it (founder round 2). |
| 4 | Web, office | Compose, urgent | Preset reasons, optional note (no health details), recipients with their 002 flags, escalation line, preview of lock screen and in-app text with hairline borders. The urgent/non-urgent switch uses the main tint, and urgent the danger tint, never ink (founder round 2). |
| 5 | Web, office | Compose, non-urgent | Subject, message, proposed slots or "guardian proposes", recipients, reply-by date. |
| 6 | Web, office | Group tracking board | Counts by answer, escalation warning, rows sorted by what needs action, «اتصال» opens the existing call sheet, «سُلِّم» records hand-over. Rows are one line each: guardian name and relationship only; when they opened it, calls and co-guardians are on the request history (founder round 3). |
| 7 | Android + iPhone, guardian | Lock-screen push | Generic text. iPhone: time-sensitive + long-press quick replies. Android: own high-importance channel with action buttons. |
| 8 | Android + iPhone, guardian | Urgent request detail | ETA, «أنا قادمة», «سيأتي شخص آخر», «اتصلوا بي», call the school. |
| 9 | Android + iPhone, guardian | "Someone else will come" | Name, relationship, ETA; ID check at hand-over. |
| 10 | Android + iPhone, guardian | Home after answering | Answered request pinned above the child's day until hand-over; the non-urgent request below it. |
| 11 | Android + iPhone, guardian | Where a request lives (decided, option A): Home card, child's page «طلبات المدرسة» | See "Where a request lives" below. |
| 12 | Android + iPhone, guardian | Non-urgent request detail | Slot choice in place of «أؤكّد الاطّلاع»; opened from its push, its Home card or a request list, never from «الرسائل». |
| 13 | Android + iPhone, office (033) | Office home | Escalated request first with a direct call button; group request as one progress card. |
| 14 | Android + iPhone, office (033) | Request tracking | Per-guardian state, call buttons, history, close on hand-over. |

Not drawn: the register's per-pupil menu entry, the request history page on web, dark mode, Daftar style,
French/English, 200% text. The phone screens share one layout on both platforms (017 FR-003); only OS chrome differs.

## Founder rules that apply to every screen

- Tables keep one uniform row height: one line per row, only the information that table needs. Detail lives on
  the page the row opens (round 3).
- No side drawers on the web: a centred modal on desktop, a bottom sheet on narrow web and phones.

## Where a request lives: decided (founder, round 3: option A)

Founder round 1: «الرسائل» is for group chats and announcements; a request does not fit there. Checked: 033 FR-015
makes «الرسائل» the segments الإعلانات, المحادثات and الاقتراحات; 033 FR-019 fixes the guardian bar at الرئيسية،
الحضور، الأسبوع، الرسائل; the child's page (iPhone `FamilyProfileViews.swift`, reached from «ملفات الأبناء») holds
the child's status, details, «متابعة الحفظ» and groups.

**Decided: Home card while open, «طلبات المدرسة» on the child's page.** The push opens the request detail
directly. An open request is an action card on Home: urgent until the office records the hand-over, non-urgent
until answered or past its reply-by date. The child's page lists every request for that child, current first, then
past. A request never appears in «الرسائل». The office still sends it through 005's delivery.

Considered and not taken:
- B · one «طلبات المدرسة» page for all children, from a Home tile: a new page that would be mostly empty.
- C · no list (push and Home card only, history on the attendance day): an unanswered request is lost once its card
  is gone. Its idea of showing the pick-up on that day's attendance record is kept on the Home day card.

## What the existing product already gives us

- 002: guardian links with relationship, contact priority, "receives attendance", payer and verified-number
  flags; the call sheet; contact numbers behind the separate `contact_visibility` permission.
- 004: teacher absence, cover decisions (assign, cancel, uncovered), and calls logged with an outcome
  (تم الرد، لا رد، رقم خاطئ، تُركت رسالة). The cancellation itself sends nothing to families today (FR-010).
- 005: "urgent" already means important plus acknowledgement requested; per-recipient tracking (not opened,
  opened, acknowledged); reminders; calling from the tracking view; an urgent follow-up owner with a backup.
- 037: the push carries only the school name and a generic line; urgent notices sit in the mandatory
  "الإعلانات الضرورية" category; there are no quiet hours; push is best effort.

## Open product questions, with a recommended answer

1. **What is a presence request, and does it reuse 005?**
   Founder rounds 1 and 3 settled what the guardian sees: a request is not a message, never shows in «الرسائل», and lives on Home while open and on the child's page.
   Recommend a request object of its own on the guardian side (Home card, child's page, its own detail with a
   structured answer), tied to one child. Underneath, the office side can still reuse 005's delivery: audience
   resolution, push dispatch and categories, per-recipient opened / answered tracking, reminders and the audit
   trail. The spec should decide whether the stored record is a 005 notice of a new kind that the guardian inbox
   filters out, or a new table that calls the same delivery service. Lean: the new table, because the answer, the
   hand-over and the child link do not fit a notice. 005 has no per-child office audience today; either way 038
   adds "the guardians of these pupils".

2. **Who may send?**
   Recommend director and administrator, plus whoever holds the cover-coordinator role for the group request
   from a cancellation. Teachers cannot send but can ask the office from the register (a "flag to office"
   action, not drawn). Sending needs no contact-number permission; calling from tracking still does.

3. **Which guardians receive it?**
   Recommend: urgent goes to every linked guardian with "receives attendance" by default, in contact-priority
   order, and the office can add the others. Non-urgent goes to the first-priority guardian only, others
   optional. Guardians without the app are still selected and land on the call list (screen 4).

4. **Answer options.**
   Urgent: «أنا قادم/ة» with an ETA (15 / 30 / 60 min), «سيأتي شخص آخر» (name + relationship + ETA),
   «اتصلوا بي». Non-urgent: pick one of the proposed slots, propose another, or reply privately. The answers
   use gendered strings (`role-guardian-gendered` already exists). Recommend one answer per child per request;
   the latest answer wins and earlier ones stay in history.

5. **Should one guardian see the other's answer?**
   Screen 8 says only that the other guardian also received it. Recommend showing «زكرياء: قادم» to the other
   linked guardian so two people don't drive in, since both are already linked to the same child. Needs a privacy
   check against 031 FR-006 (which hides names between unrelated families, not between co-guardians).

6. **Escalation timing.**
   Recommend 10 minutes without any answer, or immediately on «اتصلوا بي», goes to the 005 urgent follow-up owner,
   then the backup after 10 more minutes. School setting, bounded 5–30 minutes. Non-urgent has no escalation; it
   appears under "needs follow-up" on the office home after the reply-by date.

7. **Does urgent bypass the guardian's notification preferences (037)?**
   Recommend yes, inside the app: it joins the mandatory "الإعلانات الضرورية" category, which has no off switch.
   It never overrides OS settings. On iPhone use the `time-sensitive` interruption level (Critical Alerts need an
   Apple entitlement a school app will not get). On Android use a separate high-importance channel
   «طلبات الحضور العاجلة», distinct from the current `school_inbox` channel at default importance. Non-urgent
   follows the normal preferences. There are no quiet hours today, so none apply.

8. **Health data: the lock screen, and the stored reason.**
   Lock screen (settled recommendation): the push carries only «طلب عاجل: نرجو حضوركم إلى المدرسة», with no reason
   and no child name. The reason shows only after the app opens.
   Stored reason (open decision): a request saved with «حالة صحية طارئة» is a health record about a named child
   (GDPR Art. 9), and 002 stores no health data today. The mockups show this wording on the student-page banner, the
   Today strip, the office phone home and the tracking page, so the founder can judge how visible it is. Two options:
   (a) store a neutral preset such as «ظرف طارئ» and convey the medical nature by phone; (b) keep «حالة صحية طارئة»
   with a written justification under the constitution's Data Protection rule, a retention limit, and visibility
   limited to the office roles that handle the request. Either way the medical reason has no free-text detail and
   the note keeps the existing hint «لا تكتب تفاصيل صحية أو طبية.». Lean: (a) unless the school says the label
   changes how fast families react.

9. **"Someone else will come": who checks the person at the gate?**
   (Related, founder round 2: the waiting place on a group request is optional. When empty, the message tells
   guardians to come to the office; the office can name another place.)
   The product has no authorised pick-up list and no custody restriction (002). Recommend recording the name and
   relationship the guardian gives, and the office checking ID at hand-over («سُلِّم» asks who collected the child).
   An authorised pick-up list is a separate feature; flag it for the founder.

10. **Hand-over and closing.**
    Recommend the request stays open until the office records «سُلِّم» (to whom, when) or cancels it with a reason.
    The guardian's pinned card stays until then. Should this hand-over also feed the 004 release queue? Recommend
    yes for the group case, so the cancelled session's pupils show as released.

11. **Group request from a cancellation.**
    Recommend the option is ticked by default on the cancel confirmation, skips pupils who still have another
    session that day, and names a waiting place. Open question for the founder: do some pupils go home alone
    (older pupils, written consent)? If yes, 002 needs a per-pupil flag and those pupils are excluded.

12. **Fallback when push fails.**
    No SMS (deferred in PRODUCT.md) and no email for urgent (too slow). The fallback is the office call list and
    the inbox. Guardians with no app or no token appear in the tracking view as «لم يصله إشعار» with a call button
    from the start, without waiting for the timer.

13. **Audit trail.**
    Recommend an append-only history per request: sent (by whom, to whom, reason), each delivery, open, answer
    and change of answer, each call attempt with its outcome (reusing 004 contact events with a new purpose
    `presence_request`), hand-over, cancellation. Nothing is edited in place (constitution IV). Number reveals are
    not audited today (002 R6); urgent calls are the case where that may change.

14. **The shipped segmented control fills the selected segment with ink.**
    The founder asked for no black selected segment. The shipped web `.seg` in `static/css/components.css` (used by
    the students list status filter) does fill it with `--mb-fg`, so the mockup overrides it locally: main tint and
    main text for a normal choice, the danger tint for «عاجل». The native filter pills already use the main tint.
    Recommend changing the shared `.seg` component to the main tint for every screen, as a small design-system change
    outside 038 (spec 009/012), rather than a 038-only variant.

15. **Wording to settle with an Arabic-speaking school user.**
    New vocabulary: «طلب حضور», «استلام», «سُلِّم», «أنا قادم/ة», «سيأتي شخص آخر», «اتصلوا بي», «حالة صحية طارئة»,
    «أنهى التلميذ برنامجه ويجب أن يغادر». None of these exist in `locales/ar.ftl` today.
    The office action that opens the tracking page is «ردود الأولياء» followed by the answered count, as one link
    («ردود الأولياء 13/18»), on the Today row, the Today strip, the student-page banner and the office phone home
    (founder round 4: «متابعة الطلب» was not clear). Considered: «من سيحضر؟», «حالة الاستلام», «عرض الردود».
    «متابعة» is kept only where it means something else («متابعة الحفظ», «المتابعة العاجلة»).

## For the spec

- 038 amends 037, not only adds to it: the generic push body «لديك تنبيه جديد في بريد المدرسة» (037 FR-005), the
  Android `school_inbox` channel at default importance, and the missing iOS `interruption-level` all change for
  urgent requests. That touches `crates/app/src/inbox/delivery.rs`, `crates/worker/src/push.js`,
  `InboxMessagingService.kt` and the iOS notification router.
- Lock-screen quick replies (screen 7) skip the ETA and the "someone else" details. Recommend they require unlock
  (iOS `authenticationRequired`, Android equivalent) and «أنا قادم/ة» from the lock screen records "coming, no ETA";
  or drop them and let the notification only open the app.

- 038 adds a way to send something out of the product. Per AGENTS.md the demo build needs its own port that drops
  the request in the demo mailbox, and the push channel needs the same treatment.
- 038 adds school data (requests, answers, hand-overs). Demo data goes in `tools/seed/src/demo/` in the same change,
  covered by `tests/access/tests/demo_template.rs`.
- Every Android screen above needs its iPhone twin in the same change (`cargo run -p tokens -- parity`).
- List the push events in the spec (constitution VII): urgent request sent, reminder, escalation to the follow-up
  owner, answer received (office, optional).
- Access tests: a guardian of another child cannot see or answer the request; a teacher cannot send; calling from
  tracking needs `contact_visibility`.
