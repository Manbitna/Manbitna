# 040 · Behaviour notes: mockup notes

Mockups only. There is no spec, plan or code yet. The next step is `/speckit-specify`. The screens show one
answer to each open question so the founder has something to react to. The `Q#` tags on the screens point
to the list below, and none of those answers is settled.

Open `index.html` through a local server at the repository root, for example
`python3 -m http.server 8000`, then go to `/design/mockups/040-behaviour-notes/`. Opened from `file://`, the browser
may refuse the web fonts and fall back to system Arabic fonts. `?s=<screen-id>` shows one screen on its own at its real size; the board shows each screen in an
iframe at that size, with the page's own source passed as `srcdoc` (no network request, so a proxy's
`frame-ancestors` policy such as Plannotator's live mode cannot blank it), so the product's own breakpoints
apply. Plannotator annotates the board text and captions; text inside the frames can be selected but not
annotated, since Plannotator does not reach into iframes. `overview.png` is the whole board (1900 px wide; desktop frames at 60 %, phones at 100 % and 93 %).

## How it is built

- Every frame loads the shipped `static/css/tokens.css`, `base.css` and `components.css` (Waha style,
  Sidr palette, light mode). It reuses the real markup: the app shell and rail, the bottom bar, the
  register rows, `.sheet` and `.dialog`, the 005 notice with its acknowledgement block, the private
  `.thread`, the 002 call sheet, `.history-list`, the `.filter-bar` and table from 030, and the
  `.page-header.band.lattice` header.
- The icons are the shipped sprite (`static/icons.svg`), copied inline. No icon was added.
- New pieces are classed `bn-*` and use only `--mb-*` tokens: the kind chip, the preset tags, the guardian
  preview card, the timeline dots and the register row's «ملاحظة» button.
- Selected states use the school's colours, never black (founder, final round). The shipped `.seg` fills its
  selected segment with ink (`.seg-input:checked + .seg-text` in `static/css/components.css`). In this
  mockup every selected segment and filter uses the school tint with main-colour text and a 1px main outline,
  the same override 038 uses. The danger tint is used only where the option means danger (the «حادثة»
  kind). Tabs keep the shipped main-colour underline and the child switcher keeps its surface pill; neither
  was black. The only dark fill left is the shipped toast, which is not a selected state. **Design-system
  follow-up:** change the shipped `.seg` selected style product-wide (web, Android, iPhone) as a separate fix,
  not inside 040.
- No side drawers (founder, round 1). Every form that opens over a page uses the shipped `.sheet`: a centred
  modal from 600 px wide, a bottom sheet below that, in the apps and on a narrow browser alike.
- The phone frames use the native bottom bars from 033: teacher الرئيسية، السجلات، الرسائل، المدرسة;
  director الرئيسية، الجدول، الرسائل، المدرسة; guardian الرئيسية، الحضور، الأسبوع، الرسائل. They leave
  out المسح because it depends on a school setting. The desktop frames use the web rail from
  `crates/app/src/nav.rs`.
- All data is fictional and comes from the demo school (مدرسة النور النموذجية). Staff and groups are taken
  from `tools/seed/src/demo/`: نبيلة حداد is the director, أمينة بوزيد teaches the الثانية أ class, and
  سعيد قدّور، خالد بن صالح، هند راشدي and رشيد زيتوني also teach. Pupils and families are made from the
  seed's name lists. The behaviour examples are mild: talking in class, homework, helping a classmate and
  a minor scuffle.

## Screens drawn (27)

| # | Screen id | Device | What it shows |
|---|---|---|---|
| Teacher | | | |
| 1 | `t-register` | Android | The live register with a visible «ملاحظة» button on every pupil row: one tap opens the compose sheet for that pupil |
| 1b | `t-register-sent` | iPhone | Back in the register after sending: a toast confirms, and the row's button shows the count of notes this lesson |
| 2 | `t-compose` | iPhone | Compose step 1, a sheet over the register: the pupil, the kind (إشادة / تنبيه / حادثة), one or more motives plus «أخرى» (multi-select), optional text (280 characters, with the "no health details" hint) |
| 3 | `t-audience` | Android | Compose step 2: the audience (direction only / guardians only / both) and a preview of exactly what the family will read, plus a line saying the push is generic |
| 4 | `t-group` | Android | Group page («مجموعاتي ← الثانية أ») with several pupils ticked and «ملاحظة سلوك للمحدَّدين (3)» |
| 4b | `t-multi` | iPhone | Several pupils at once, which makes one record per child; the preview switches child by child and the motives follow each pupil's gender; «أخرى» is ticked, so the text is required and focused |
| 5 | `t-web-student` | Desktop | Teacher's web student page with a new «السلوك» tab: her notes, colleagues' positive notes, and the compose form opened as a centred modal |
| 6 | `t-history` | iPhone | «ملاحظاتي»: every note and its fate (read, forwarded, acknowledged, replied, corrected, withdrawn) |
| Direction | | | |
| 7 | `d-feed` | Desktop | «ملاحظات السلوك» feed under التواصل والإدارة with an unread badge, summary figures, filters (unread, kind, follow-up, group, teacher) and a table |
| 8 | `d-detail` | Desktop | Note detail with the actions: acknowledge, reply to the teacher, forward to guardians, call a guardian, follow up later. The note's events are listed on the side |
| 9 | `d-forward` | Desktop | Forward a direction-only note to guardians: choose which guardians, add an optional word from the direction, ask for acknowledgement, preview. A centred modal |
| 9b | `d-forward-phone` | Android | The same forward as a bottom sheet, as it also appears on a narrow browser |
| 10 | `d-phone-feed` | Android | Director's phone home with a decision row «4 ملاحظات سلوك جديدة» and the stacked list |
| 11 | `d-phone-call` | iPhone | The 002 call sheet opened from a note, then the 004 contact outcome |
| 12 | `d-student` | Desktop | Student record «السلوك» tab for the office: every teacher's notes on a timeline, the call outcome inline, a correction shown, and the term's counts |
| Guardian | | | |
| 13 | `g-lock` | iPhone | Lock-screen push. It is generic: school name and «لديك تنبيه جديد في بريد المدرسة.» |
| 14 | `g-shade` | Android | Notification shade with the same generic text |
| 15 | `g-home` | Android | Home: an unacknowledged note is an action card above the child's day (038's card pattern), until «أؤكّد الاطّلاع». Praise uses a calmer tint and a secondary button |
| 16 | `g-detail` | iPhone | The note detail, opened straight from the push, the Home card or the child's list: the 005 «أؤكّد الاطّلاع» and «ردّ خاص» |
| 17 | `g-reply` | Android | After acknowledging: «تم تأكيد الاطّلاع», then the private thread with the teacher under the note (not in «الرسائل») |
| 18 | `g-child` | iPhone | The child's page: «ملاحظات المعلّمين» (current, then past, newest first) right under 038's «طلبات المدرسة», including a withdrawn note as one quiet line |
| Corrections | | | |
| 19 | `c-correct` | iPhone | Teacher corrects a sent note. The original stays visible, the new text needs a required reason, and a warning says the family will see «تصحيح مهم» |
| 20 | `c-withdraw` | Android | Withdraw dialog with a required reason. The note stays in the office history marked «سُحبت» |
| 20b | `c-guardian-home` | Android | After a correction the Home card comes back with «تصحيح مهم» and asks to acknowledge the new version |
| 20c | `c-guardian-list` | iPhone | The child's list after the correction: «تصحيح مهم» on the note, and «سحبت المعلّمة هذه الملاحظة» with its reason |
| 21 | `c-guardian` | iPhone | Guardian sees the «تصحيح مهم» badge, the current text, the note's history and the first version under a disclosure |
| 22 | `c-audit` | Desktop | Office audit of one note: both versions side by side and every event (written, read, opened, acknowledged, replied, corrected) |

## Where a note lives for the family: decided (founder, aligned with 038 option A)

The founder ruled that «الرسائل» is for group chats and announcements, so a behaviour note does not appear
there, exactly as decided for 038's presence requests ("Where a request lives", option A, in
`design/mockups/038-guardian-presence-request/NOTES.md`).

- **Push:** generic text (037 FR-005); a tap opens the note detail directly.
- **Home:** a note the guardian has not acknowledged yet is an action card above the child's day, in 038's
  card pattern, with «قراءة الملاحظة». It goes away once acknowledged. Praise uses a calmer tint and a
  secondary button. A correction brings the card back with «تصحيح مهم» until the new version is
  acknowledged.
- **Child's page:** «ملاحظات المعلّمين» sits right under 038's «طلبات المدرسة»: current notes (awaiting
  acknowledgement) first, then past ones, newest first. A corrected note carries «تصحيح مهم»; a
  withdrawn note the family had already seen stays as one line, «سحبت المعلّمة هذه الملاحظة», with its reason.
- **Note detail:** acknowledgement and «ردّ خاص» stay here, and the reply thread opens under the note.
- **Delivery:** the school can still send notes through 005's delivery underneath (recipients, opened and
  acknowledged states, private threads). Only the place where the family finds them changes.

## Entry points

- **Teacher, phone:** the «ملاحظة» button on every register row (one tap, no menu), the student page (a new
  tab or a header action), the group page for several pupils, and «ملاحظاتي» in the School hub (033).
- **Teacher, web:** the same «ملاحظة» button on the web register rows, the student page («السلوك» tab plus the header action «ملاحظة سلوك»), selected pupils on
  «مجموعاتي ← الثانية أ», and a proposed «ملاحظاتي» entry in the المجتمع المدرسي section.
- **Direction:** a new rail entry «ملاحظات السلوك» under التواصل والإدارة with an unread badge, a decision
  row on the director's home, the student record's «السلوك» tab, and the School hub on the phone.
- **Guardian:** the push (generic) opens the note detail directly; an action card on Home while the note
  is unacknowledged; the «ملاحظات المعلّمين» list on the child's page (from «ملفات الأبناء»). Never «الرسائل».

## Proposed new Arabic strings

All of these need review by an Arabic-speaking school user before they go into `locales/ar.ftl`:

- Name and labels: ملاحظات السلوك، ملاحظة سلوك، ملاحظة (row button)، ملاحظاتي، أُرسلت الملاحظة عن { $name }
- Kinds: إشادة، تنبيه، حادثة
- Motives (each needs a feminine variant, see question 21), plus «أخرى» in every kind: ساعد زميله، شارك بفاعلية، أتقن الحفظ، رتّب مكانه / الكلام أثناء الدرس، لم يُحضر الواجب، لم
  يُحضر أدواته، تشتّت الانتباه / شجار بسيط مع زميل، إتلاف أدوات، خروج دون إذن
- Compose: الأسباب، اختر سببًا أو أكثر، صف «أخرى» (مطلوب)، المرسَل إليهم، الإدارة فقط، أولياء الأمور فقط، الإدارة وأولياء الأمور، هكذا تقرؤها الأسرة
- Direction actions: إحالة إلى أولياء الأمور، ردّ على المعلّم، متابعة لاحقًا
- Guardian: ملاحظات المعلّمين، ملاحظة من المعلّمة، إشادة من المعلّم، قراءة الملاحظة، قراءة الإشادة، قراءة
  النسخة المصحَّحة، بانتظار تأكيدك، سحبت المعلّمة هذه الملاحظة
- States: سُحبت، صُحّحت

Existing keys reused as they are: inbox-acknowledge, inbox-acknowledged, inbox-private-reply,
conversations-private-warning, inbox-significant-correction, inbox-alert-prompt, call-sheet-*,
contact-outcome-*, register-*, nav-*.

## Open product questions (recommended answers)

1. **How a teacher starts a note from the register.** *Decided (founder, round 1): no menu.* A ⋮ menu was
   judged too deep for a teacher mid-lesson. Every pupil row (`MbRegisterRow` on Android and iPhone, the web
   `register_row`) gets a visible «ملاحظة» button beside the name. One tap opens the compose sheet with that
   pupil already chosen, and closing it returns to the same place in the register. After sending, the button
   shows how many notes were written this lesson, and a toast confirms. *Still open:* the button adds a
   control to every row of the most-used screen; check it at 200% text size and on the smallest Android
   phone, where the four marks already wrap two by two. Writing a note must never lose unsent marks, offline
   included: a note written offline queues with the register.
2. **Kinds and motives.** *Decided (founder, round 1):* motives are multi-select, and every kind has an
   «أخرى» (other) motive. Selected motives are ticked chips on the school tint, and the label counts them
   («2 مختارة»). Ticking «أخرى» makes the free text required and moves focus to it. The family sees the
   chosen motives as chips plus the text; «أخرى» itself is not shown to the family, since the text says
   what it is. The direction feed shows up to two motive chips per row. *Still open:* is there a
   maximum number of motives (recommendation: none, the list is short), and does a school edit its own
   motive list (recommendation: not in v1). Each kind's look: praise, concern and incident must not borrow the attendance colours (the concern and incident must not borrow the attendance colours (the
   green «حاضر» and the red «غائب»), because those meanings are fixed. *Recommendation:* every kind always
   shows its icon and its word. Use the school tint for praise, a neutral chip for concern, and the danger
   red only for an incident (DESIGN.md already lets absent red stand for danger). The icons are
   thumbs-up, circle-alert and triangle-alert from the current sprite. A star or medal icon would be a
   `design/tokens.json` change, so none is drawn.
3. **Audience, and whether the direction reviews before guardians see a note.** *Recommendation:* the teacher
   chooses every time, with no default. Praise can go straight to the family. A concern can go to the
   family or the direction. **An incident goes to the direction only**, and the direction decides whether to
   forward it or call. A per-school setting «مراجعة الإدارة قبل الإرسال للأسرة» (direction review before
   the family sees a note) can make every note go through the direction first, and is off by default.
4. **Several pupils in one note.** *Recommendation:* the composer writes one record per child. The
   preview is shown per family. A warning says not to name other pupils. The server never puts another
   child's name in a family's copy (constitution III, no cross-child disclosure). Free text is not
   rewritten; the teacher is warned.
5. **Navigation.** No entry exists today, and the bar has five slots at most. *Recommendation:* no new
   bottom-bar tab. On the web, add «ملاحظات السلوك» to التواصل والإدارة for the office and «ملاحظاتي» to
   المجتمع المدرسي for teachers. On the phone, add an entry to the School hub (033) and a decision row on
   the home screen.
6. **Direction actions.** *Recommendation:* acknowledge (the teacher sees «اطّلعت المديرة»), reply to the
   teacher privately, forward to guardians, call a guardian (002 call sheet with the 004 outcome),
   and follow up later (a reminder for the direction only). Each action is an event on the note.
7. **Visibility to other teachers.** *Recommendation:* a teacher sees what she wrote. Teachers who
   currently teach the same pupil also see colleagues' **praise** only, never concerns or incidents. Every
   read is re-checked against the current teaching assignment. The direction sees everything.
8. **Forwarding.** *Recommendation:* the teacher's words are forwarded unchanged. The direction may add a
   separate signed word but never edits the teacher's text. A forward is a new record (who, when, which
   guardians).
9. **Which guardians receive a note.** This matters for separated parents and for guardians without
   access to the child. *Recommendation:* every currently linked guardian of that child who receives
   notices, which is the same rule as 005. The direction can untick a guardian when forwarding. A teacher
   cannot choose guardians.
10. **Student timeline and patterns.** *Recommendation:* the office sees a per-term count by kind. There is
    no score or ranking and no automatic alert in v1.
11. **Link with 029 progress reports.** *Recommendation:* not in v1. Later, the term report could include
    only a count of praise notes, opt-in per school. Concerns and incidents never go on a printed report.
12. **Push content.** It is fixed by 037 FR-005: school name plus «لديك تنبيه جديد في بريد المدرسة.», with
    no child, kind or text, even for praise. A tap opens the note detail directly, never «الرسائل». *Open:* is this a mandatory push category or an optional one
    («ملاحظات المعلّمين»)? *Recommendation:* optional, on by default, like 037's other optional categories.
13. **Positive notes.** *Recommendation:* they are first-class. They are the first kind offered, they have
    their own presets, and they show the same calm card to the family. Praise should be the most common
    note.
14. **Guardian replies.** *Recommendation:* yes, through 005's private reply. The thread is between the
    family and the note's author. The direction can open it only after recording a reason (005 FR-014).
    The thread opens from the note detail, not from «الرسائل» (founder, aligned with 038).
    The family cannot reply to a direction-only note it never received. Acknowledgement stays an explicit
    act (005 FR-012).
15. **Corrections.** *Recommendation:* a correction is a new version with a required reason. The family sees
    «تصحيح مهم» and the history, including the first version. A correction made after the family
    acknowledged asks for acknowledgement again. Corrections are possible for 7 days; after that, only the
    direction can withdraw.
16. **Withdrawal.** *Recommendation:* a withdrawal is a new «withdrawn» record with a reason. The note
    leaves the Home card. If the family already opened it, the child's «ملاحظات المعلّمين» list keeps one
    line, «سحبت المعلّمة هذه الملاحظة», with the reason, instead of silence. If they never opened it, it
    simply disappears for them. It stays in the office history and the audit trail. A withdrawal is never a
    deletion.
17. **Audit trail.** *Recommendation:* each note keeps every version and every event: written, forwarded,
    read by the direction, opened, acknowledged, replied, corrected, withdrawn and called. They are visible
    to school administrators as with 001's audit. Opening a note is recorded but changes nothing (030
    FR-007).
18. **Retention.** *Recommendation:* notes are kept for the pupil's enrolment plus one school year, then
    removed through the retention and exit process. Withdrawn notes follow the same clock. The legal
    retention period under Law 18-07 is decided in the plan, as the constitution requires.
19. **Sensitive content.** Notes concern minors. *Recommendation:* use the 029 limit (280 characters) and
    its "no health details" hint. Note text is excluded from search results, previews, push and exports,
    except an export by the director, which is logged. Anonymous notes are out of scope, as in 030.
20. **Students' own view.** It is not drawn. *Recommendation:* students do not see notes in v1, and the
    family decides what to share.
21. **Gendered wording.** The presets are verbs and adjectives that agree with the pupil: ساعد زميله for a
    boy, ساعدت زميلتها for a girl, لم يُحضر / لم تُحضر الواجب. *Recommendation:* each preset is one Fluent
    message with a gender selector (the `i18n` crate already has `Gender`), chosen from the pupil's record,
    so a note for three pupils shows each family the form for its own child. Free text is never rewritten.
    The compose screen says so, and suggests wording that needs no agreement («مشاركة متميّزة…»).
    With several motives, each one is resolved on its own for each pupil, so a girl's family reads «شاركت
    بفاعلية · رتّبت مكانها» while a boy's family reads «شارك بفاعلية · رتّب مكانه».
