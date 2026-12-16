# Feature 032 — Student progress on Android and iPhone

Draft · 16 December 2026 · [Interactive phone design](../../design/mockups/032-mobile-progress/index.html) · [Screen guide](screens.md)

This is the native follow-up to [029](../029-student-progress/spec.md). Its rules, roles, data,
Warsh references, school settings and Arabic terms remain authoritative. This change delivers
the design and specification. Native implementation and the JSON contract are a later milestone.

## User scenarios and testing

### US1 · Family and pupil (P1)

A guardian opens progress from a linked child and compares the month with the previous month.
On switching to the repetition map and then memorization, the same passage is visible.
A student opening their own progress sees the same evidence without teaching actions.

### US2 · Teaching (P1)

An assigned teacher opens a pupil from the group roster, chooses a passage, records a recitation
or repetitions alone, then returns to the same group and filter. The family sees a confirmed save
on its next read. A mistake is corrected with a reason, preserving the original.

### US3 · Office (P2)

A director or administrator filters for unfinished practice, inspects the original passage,
sets a learning unit or goals and prints one report. Changing the school deduction changes only
the absence result. Teaching controls are absent in the office role.

### US4 · Follow-up (P2)

A teacher records a late exercise, term feedback and a home activity. A family opens schoolwork
and earned recognition from the report. None of these actions changes a grade.

### Edge cases

- Handle an empty school, partial intervals, a real zero mark, unassessed practice, excess
  repetitions and a pupil changing groups as in 029. Never fabricate history in an empty state.
- Recheck access after backgrounding, a school or role switch and before print. Dismiss stale
  sheets and clear inaccessible content if a link or assignment expires.
- Keep a permitted draft after validation or a network failure. If the result is uncertain,
  check for the original save before retry. Never double-credit practice.

## Requirements

- **FR-001** Both phone apps expose the same destinations and actions as 029 FR-001–005,
  FR-009 and FR-014. Use one Arabic-first RTL header with school, role and pupil context.
  Preserve the caller, group, period, filter and scroll position on return. Keep the
  existing role shell visible on the roster and every pupil screen.
  Preserve the global bottom bar for guardians, students and teachers,
  including permitted suggestions and unread counts. Office users keep their drawer.
  Place the four local text tabs directly below the pupil selector and above the period or
  unit controls, in web order. Keep the row visible on vertical scroll. Allow horizontal
  scrolling on narrow screens and reveal the selected tab. Changing a local tab leaves
  the global selection unchanged. Hide local tabs on the roster.
- **FR-002** Apply 029 FR-020–023 to every read, link and write. Guardians select only linked
  children. Students see themselves. Assigned teachers alone record. No substitute, payer-only,
  unrelated family, former teacher or cross-school access. An office role never inherits the
  teaching actions of another role.
- **FR-003** Present الحصيلة and الغياب with the web period controls, comparison, dated days,
  separate results and absence policy of 029 FR-010–013. Absence comes from released registers.
  A progress screen cannot edit attendance. Use the same calendar, display preferences and digits.
- **FR-004** Preserve the web rosette, night landscape, emerald خريطة الحفظ and blue خريطة التكرار.
  Stack the map, labelled legend, juz, hizb and passages vertically. Provide an accessible
  alternate selector for all 30 juz and 60 hizb. Show the overall result and selected subtotal,
  preserve passage position across maps and offer the next unfinished assignment (029 FR-006, 015–016).
- **FR-005** Support the seven units, example, exact verse bounds, short-surah shortcut, temporary
  guardian preview and original passage history of 029 FR-017–019. Keep the same attribution.
  Reopening a cross-boundary assignment from either side never duplicates its target or credit.
- **FR-006** Support the lesson plan, date, kind, optional mark, prompts, errors, repetitions,
  additional practice, corrections and voids under 029 FR-012–013, 016 and 024–025. Show the
  original assignment and remaining amount before save. Only confirmed saves update results.
- **FR-007** Include roster filters, goals, school deduction, exercise creation, withdrawal with
  reason, hand-ins, term feedback and home activity under 029 FR-004, 011, 026–030. Keep
  achievements and schoolwork inside الحصيلة. Print the authorised single-pupil A4 report
  or earned certificate through the system print sheet without navigation or other pupils.
- **FR-008** Support the app’s light and dark appearances, RTL and LTR, text scaling, safe
  areas, keyboard avoidance, reduced motion and TalkBack/VoiceOver. Provide text for map state
  and totals, labelled touch alternatives of at least 48 dp on Android and 44 pt on iPhone,
  logical focus order and focus restoration. Never depend on colour or a precise ring tap alone.
- **FR-009** Distinguish loading, empty, access loss, validation, pending and retry states. Back
  dismisses the active sheet first. Confirm discarding edited forms. Reconcile uncertain writes
  before retry and clear private state on identity change. No new notifications or outbound channels.

### Key entities

Reuse [029’s model](../029-student-progress/data-model.md). Client view state includes the active
membership, pupil, period, map position, display preview and draft. A preview never changes a
learning preference. No additional pupil data is collected.

## Success criteria

- **SC-001** All four destinations and seven units work on both platforms at 320–430 logical
  pixels without sideways page scrolling. Large text leaves every action reachable.
- **SC-002** For identical released records each role sees the same permitted totals, passage
  references, mastery states and awards on web, Android and iPhone. Repeat 029 SC-001–010
  where active, including the second school and negative access matrix.
- **SC-003** Assign الملك 4–7, record 5/10, regroup into quarters and complete the original.
  Exactly ten repetitions are credited. The average mark is unchanged. Repeating an uncertain
  save does not duplicate the entry.
- **SC-004** A screen-reader user reaches each juz without targeting a narrow sector, returns
  to the same passage after closing a sheet and can print only the selected pupil’s document.
- **SC-005** School, role and pupil changes leave no previous pupil’s data on screen. Office
  and family roles never receive unauthorized actions. A withdrawn relationship blocks rereads.
- **SC-006** At 320 and 390 logical pixels, switch among all four local tabs, scroll to a
  passage, open Messages from the global bar and return. The pupil, local tab, period and
  passage are restored. The office drawer remains available throughout office views.

## Assumptions

The design uses fictional local data and illustrates authority without enforcing it. Confirmed
writes need connectivity. The separate offline attendance register is unchanged. The native
release requires a reviewed API contract, device testing, Arabic school review and parity checks.
