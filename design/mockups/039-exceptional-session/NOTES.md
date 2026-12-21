# 039 · Exceptional extra session: mockup notes

Mockups only. No spec, plan or code yet. The next step is `/speckit-specify` for 039, using the
decisions below. Founder feedback rounds 1 and 2 (Plannotator) are applied.

Open `index.html` directly from disk (fonts, icons and the lattice are inlined; the product CSS
loads from `../../../static/css/`), or from any local server at the repository root. Add `?overview`
to the address for the strip that `overview.png` was taken from.

## What already exists

- **003 FR-014** already lets the office add an extra one-off session: the page «إضافة حصة إضافية»
  (`office/session_change_dialog.html`, adding mode) takes group, date, start, end, teacher, room and
  a required reason. The result is a draft, published from «مسودّات للنشر» (`office/changes.html`) or
  applied at once with «تأكيد التغيير».
- **003 FR-012** blocks double-booking of a group, a room or a teacher, and flags pupils whose groups
  overlap. 019 draws that overlap in the week.
- **003 FR-019** lets guardians and students see the child's published sessions and marked changes.
- **027 FR-005 and FR-019** already count "additional sessions" in session search and in the scanner's
  register resolution.
- What does not exist: a teacher entry point, a session type, a mark for an extra session in the week
  table (`SessionMark` in `crates/app/src/ui.rs` covers cancelled, room, time, cover, substitute and
  overlap only), and any notice to the direction or to families.

039 therefore adds entry points and visibility on top of the sessions 003 already stores.

## Founder decisions (round 1)

1. **Inform only, no approval.** "For now no approval, that adds way too much complexity for now, we
   can do it later." A session is live as soon as it is added; the direction is told and can mark it
   seen, edit it or cancel it.
2. **Who may add: all.** "All for now for simplicity." Every teacher and the direction (director and
   administrator) can add an extra session. No school on/off setting.
   *Assumption to confirm:* a teacher adds only for groups she teaches on that date, with herself as the
   teacher. 003 FR-021 already limits what a teacher sees, so this costs nothing.
3. **Families: inbox notice plus push.** "Notice in the inbox + a push notification." An automatic
   005 notice to the linked guardians of the group, with a push in 037's «school notices» category, and a
   follow-up notice and push when the session is cancelled. The session also shows in the child's week
   (003 FR-019).
4. **Teacher pay: not now.** Out of scope for 039.
5. **Reason: optional.** «السبب (اختياري)» on the add form, on web and phones, for teachers and the
   office. 003 requires a reason for its changes today; 039 relaxes this for extra sessions only. The
   reason is shown to the direction and kept in the trail; when empty, the direction's view says
   «لم يذكر المعلّم سببًا». Families never see the reason, so the notice reads the same either way.
6. **No side panels on the web** (general rule, given on 040). Details open in a centred modal on
   desktop web and a bottom sheet on narrow web and phones. The availability check in the add forms
   sits inside the form, under the room field.

## Founder decisions (round 2)

7. **Room: optional for everyone.** "Should not be required." Teachers and the office may leave
   «الغرفة (اختيارية)» as «بلا غرفة», on web and phones. With no room, the room-conflict check does
   not run (its line shows «لم تُختر غرفة» in a neutral state), and the session shows without a room
   line in the week table, the direction's list and the family notice. Drawn in 2.4 and the legend.
8. **Office home strips in one row.** "Can we put this in the same row as the above? When it
   exists." When the late-registers strip is there, the two strips share one row, half the width
   each; when only one exists it takes the full width; on narrow web and phones they stack. Proposed
   as `.of-strips` (CSS grid, auto-fit). Drawn in 2.1.

## Later / out of scope

- Approval of teacher-added sessions by the direction: deferred by the founder, may come later.
- Teacher pay for extra sessions (007): out of scope for now.

## Screens drawn

Demo school «مدرسة النور النموذجية» (Sidr), the term week of 13 to 19 December 2026, with "today" on
Tuesday 15 December. The seeded winter break starts on the 20th. People come from
`tools/seed/src/demo/`: teacher أمينة بوزيد, director نبيلة حداد, and the guardian persona (named
فاطمة عثماني here).

| # | Role | Web (1280 px, real shell and CSS) | Android (412 px) | iPhone (393 px) |
|---|---|---|---|---|
| 1.1 | Teacher | «جدولي» week table with the new header action «إضافة حصة إضافية» | Her week (028 agenda) with «+» in the top bar | Her group page with the «إضافة حصة إضافية» button |
| 1.2 | Teacher | Form with the check inside it (room taken, pupils overlapping, the rest clear), optional reason | Form step 1: when and where, room error, free-room chips | Form step 2: type, optional reason, note, submit |
| 1.3 | Teacher | Week table after adding: success banner, extra slot in the proposed style | Her week with the extra lesson block | The register on the day, marked «حصة إضافية» |
| 2.1 | Direction | Office home (027): the late-registers strip and the new «حصتان إضافيتان جديدتان» strip in one row | Push notification on the lock screen | Director Home (033) with a card |
| 2.2 | Direction | New daily tab «الحصص الإضافية»: full-width list, a centred modal for one session (here with no reason) | List of the week | One session as a bottom sheet over the list |
| 2.4 | Direction | The existing 003 add page, extended with type and the inline check (teacher conflict), no room chosen, reason left empty | Director's «الجدول» tab with «+» | Teacher picker, free teachers first |
| 3.1 | Guardian | none | Push on the lock screen; the inbox notice | The cancel follow-up notice; the child's week with the extra mark |

The proposed product CSS is at the top of `index.html`, marked "PROPOSED": `.wg-slot[data-extra]` and
`.chip[data-kind="extra"]`, plus `.of-strips` for the home strips. An extra session uses the school's second colour for its fill and border,
a plus icon and the word «حصة إضافية», so colour is never the only signal. Dashed borders already mean
cancelled and the late-coloured edge means flagged, so neither is reused.

## Entry points

- Teacher, web: «جدولي» header band, and each group page «مجموعاتي ← المجموعة».
- Teacher, phones: «+» on her week (Home → «جدولي», or المدرسة → التخطيط), and a button on each
  group page. The group is prefilled and locked when she starts from a group.
- Direction, web: the new «الحصص الإضافية» daily tab and its header action, plus the existing
  «مسودّات للنشر» page. The home strip links to the tab.
- Direction, phones: «+» on the «الجدول» tab, and the Home card that opens the list.
- Families: the push and the notice in الرسائل; the child's week.
- No new item in any navigation, so 033's School sections and favourites stay as they are. The list
  can be filed under التخطيط.

## Still open, with recommended answers

1. **How far ahead?** Recommended: from now (if the start is still ahead) to the end of the current
   term, inside the group's activity period. 003 already refuses dates outside it with
   «changes-error-outside-term». The past is not allowed. A session already held but never recorded
   goes through the office (004 corrections). Same-day adds are allowed and still notify families.

2. **Cancelling and editing.** Recommended: the person who added it, and the office, can edit time,
   room, type and note, or cancel, until the session starts. The cancel reason is optional, like the
   add reason. After it starts, only the register can change, and corrections follow 004. A cancel is a
   new record, not a delete. It drops the session from expected registers (003 FR-015) and tells the
   direction and the families. If the teacher's assignment to the group ends, her future extra
   sessions for that group go to the office to keep or cancel.

3. **Recurring or one-off?** Recommended: one-off only in 039. A repeating extra session is a
   timetable change (a new slot, or 003's temporary timetable for a date range, for example Ramadan or
   exams), and that stays with the office. Not drawn: a hint in the office list when a teacher adds the
   same group and time several weeks in a row.

4. **Which changes notify families again?** Drawn: a change of date, time or room sends an update
   notice and push; a change of type or note does not. To confirm.

5. **Audit trail.** Recommended: every add, edit, cancel and "seen" is a new record with actor, time,
   reason when given, and channel (web, Android, iPhone, MCP). Nothing is ever rewritten. The trail
   appears in the direction's modal (2.2) and in the session's dated page. "Seen" («اطّلعت») is
   recorded per office member and only clears that person's strip and card.

6. **Conflicts.** Drawn as follows. The room, the teacher, the group, a holiday or closure, and a date
   outside the activity period are hard blocks. Pupils in another session, time outside the teacher's
   weekly availability, and a programme's non-teaching day are warnings. A teacher is only told that a
   room is taken, never whose session holds it, and she only sees names of pupils in her own group.
   The office sees all details. To confirm: should «outside the teacher's availability» block the
   office (it does in 2.4) and only warn the teacher about herself?


7. **Rest days and holidays.** With no approval step, recommended: a school-week rest day only through
   the office, and never on a published holiday or closure.

8. **Session type list.** Drawn: «حصة تعويضية», «مراجعة إضافية», «استدراك الحفظ والتلاوة»,
   «نشاط أو تقييم», «أخرى». Should schools edit this list (school vocabulary) or is a fixed list
   enough for the pilot? Recommended: fixed list for the pilot.

9. **Push to the direction.** Drawn as optional, in a staff category that 037 would need to add
   (037 today lists guardian categories). To confirm with 037.

## Notes for the spec phase (constitution checks, not drawn)

- Demo data: add extra sessions to `tools/seed/src/demo/` in the same change (one by the teacher
  persona, one by the director, one cancelled), so the template coverage test passes.
- The family notice, the cancel follow-up and both pushes need their demo implementation writing to
  the demo mailbox (`crates/app/tests/demo_mailbox.rs`).
- Android and iPhone screens in the same change (017 FR-003); `cargo run -p tokens -- parity`.
- MCP parity for the director (026): add, list, edit, cancel and mark seen.
- New SQL functions: revoked from `PUBLIC`, `EXECUTE` granted to `manbitna_app` only where called,
  and listed in the `APP_CALLABLE_FUNCTIONS` test.
- Access suites: a new `tests/access/tests/<name>.rs` module for teacher reach (own groups only, room
  holder not disclosed, no pupil names outside her group).
- New Fluent keys in ar, fr and en for every visible string in the mockups. Arabic is the source.
