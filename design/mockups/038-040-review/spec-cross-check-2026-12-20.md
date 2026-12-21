# Cross-check of specs 003, 005, 037, 038, 039, 040 (2026-12-20)

Read-only review after the parallel spec sessions. Paths are under `specs/`. Owner = the session that fixes it.

## A. Contradictions and wrong text

1. **Owner 037.** An urgent request's cancel push has no wording of its own. 038 FR-028 (cancel row, `038…/spec.md:364`) sends a mandatory push when the office cancels an urgent request. The only urgent wording, 037 FR-017 (`:117`), is «طلب عاجل: نرجو حضوركم إلى المدرسة», which would ask guardians to come in. Fix: give the cancellation a neutral line, e.g. «لديك تنبيه جديد من المدرسة.».
2. **Owner 037.** Staff push wording is not defined. 037 FR-017 (escalation, `:117`) and FR-022 (extra sessions, `:122`) only say "generic prompt". «…في بريد المدرسة» would send staff to a mailbox holding nothing for them (039 `:481`: the direction gets no inbox message). Fix: name the line for both, as FR-019 already does.
3. **Owner 038.** A teacher could see the health label. 038 FR-005 (`:272-277`) makes the urgent follow-up owner and backup "request handlers", who see «حالة صحية طارئة». 005 FR-021 (`:332`) lets a school give that assignment to anyone, a teacher included. That breaks 038 FR-003 and FR-005 ("teachers see none"). Fix: limit owner and backup to office roles for presence requests, or hide the reason from them.
4. **Owner 038.** Two answers on exports. FR-003 (`:260-261`) says the label never appears "in an export outside the request history". SC-005 (`:445-447`) says the printed collection list and exports carry the reason to handlers. Fix: pick one, and say whether the print is logged (constitution, Data Protection).
5. **Owner 038.** The MCP "neutral code" in FR-039 (`:403-406`), "urgent-reason-3", has the wrong number: the medical emergency is reason 2 in FR-002's order. A code that maps one-to-one to the medical label is still health data. Fix: return the label, or return no reason for every urgent request.
6. **Owner 040.** These lines show notes to "the office" or administrators:
   - US6 (`:181`) and FR-025 (`:306`): the office sees every note.
   - FR-030 (`:326-328`): the audit is visible to administrators.
   - FR-017 (`:281`) cites 005 FR-014, which lets an administrator open the private thread.

   They contradict FR-019, FR-026 and the Assumption at `:422` (directors only). Fix: align on directors only.
7. **Owner 037.** Wrong recipients for extra-session follow-ups. The 037 inventory row (`:87`) says "currently linked guardians of the group's pupils". 039 FR-030 and FR-031 (`:354-359`) and the edge case at `:223-224` limit updates and cancels to guardians who got the first notice and are still eligible. Fix the row.
8. **Owner 003 (039 session).** `003…/contracts/web-routes.md:22` hides weekend days "unless a programme teaches them". 039 FR-010 (`:275`) allows rest-day sessions, and FR-017 (`:302`) requires them in every week view. Fix the 003 contract.
9. **Owner 003 (039 session).** No teacher cancel in the 003 data model:
   - The `cancel_reason` enum at `003…/data-model.md:52` has holiday, closure, office and teacher_absence, nothing for a teacher cancelling her own extra session.
   - `:339` describes `cancel_note` as the reason for an "office cancellation".
   - 039 FR-026 relies on "003's cancel path".

   Fix the data model, or state in 039's "Changes to 003" that 039's plan adds them.
10. **Owner 038.** "Flag to office" belongs to neither spec. 038 `:472-473` sends it to "040's register row menu". 040 FR-002 (`:232`) says "There is no row menu", and 040 `:431` hands it back to 038. Fix: name an owner, or record it as deferred.
11. **Owners 040 and 037.** Private reply routing is inconsistent:
    - 038 `:367-368` and 037 `:93` send presence-request replies through the private-messages row.
    - 040 sends replies toward the author through teacher-notes. The push for the author's answer back to the family is in no row.
    - 005 FR-032 (`:388`) sends the reply "to the sender". For a forwarded note the sender is the director, but 040 FR-017 routes it to the author.

    Fix 040 and 037's note at `:93`.

## B. Leftover markers, stale text and citations

12. **Owners 038 and 040.** Two passages still treat the push line as open: 038 `:476-478` ("to settle in 037 before planning") and 040 `:423-425` (an "Open point… reads «…في بريد المدرسة»"). 037 FR-018 and FR-019 already settled both on «لديك تنبيه جديد من المدرسة.». Delete both passages.
13. **Owner 040.** The FR-035 table note at `:357` says the author pushes "need new 037 inventory rows". The row exists at 037 `:86`. Replace with "(037 FR-019)".
14. **Owner 037.** Citations by subject only:
    - Inventory rows `:80-89` cite "038", "039" and "040" with no FR number.
    - FR-020 (`:120`) says "any update 039 says notifies them".

    Cite 038 FR-028; 039 FR-028, FR-030, FR-031, FR-033; 040 FR-035.
15. **Owner 039.** `:347` cites 005 FR-029, but an ordinary notice sent through the per-pupil audience is 005 FR-036 (`005:409`). Add FR-036.
16. **Owner 039.** FR-005a (`:258`) cites a "school-settings permission". 001 names no such permission, only role-level settings. Cite the real grant.
17. **Owner 003 (039 session).** The amended teacher bullet in 003 FR-021 (`:291-293`) lets a teacher edit or cancel "until they start". It leaves out 039 FR-025's "register holds no mark" and "still assigned". Align it.
18. **Owner 038.** The Clarifications header at `:17` says "six questions" but seven are listed, and Q4 is superseded by Q5 without saying so. Fix.

## C. Missing obligations

19. **Owners 038 and 040.** Add the `PUBLIC` revoke plus the `APP_CALLABLE_FUNCTIONS` allowlist, and the rule that access tests are modules of the single access test binary. Only 039 has them (FR-041, FR-037).
20. **Owners 038 and 039.** Retention:
    - 038 FR-003 and FR-035 (`:262-263`, `:390`) cite "the school's retention rules", which no spec defines.
    - 039 stores a free-text reason (up to 500 characters), a note and seen marks, and says nothing about retention.

    Add a 040 FR-034-style clause: the Law 18-07 period is settled in the plan before real data.
21. **Owners 038, 039 and 040.** No spec mentions the 10 ms CPU / 50 subrequests budget. Add one line each saying the heavy work goes through queues or cron:
    - 038: the escalation trigger, and the N requests plus fan-out a group request creates in one confirm.
    - 039: the notice sent to a whole group.
    - 040: multi-pupil notes.
22. **Owner 038.** Guardian screens on the web. 038 FR-037 (`:397-399`) covers Android and iPhone only (plus the installed web app). 040 FR-036 (`:363`) covers the web too. Align 038 so guardian web keeps the Home card and child-page placement (005 FR-033).
23. **Owners 038, 039 and 040.** MCP:
    - 040 FR-038 (`:369-372`) leaves out writing a note, withdrawal and the director export (FR-031a), without the exclusion note 026 FR-019 requires.
    - 040 also lacks 026 FR-017 tool annotations.
    - Cancel is "state-changing" in 038 and "destructive" in 039. **Decision: mark cancel tools destructive in all three.**
24. **Owner 005.** 040 FR-001 (`:227`) lets a cover-only teacher send per-pupil items. 005 FR-029 (`:370`) limits teachers to "pupils currently in one of their assigned groups". Add cover in 005, or narrow 040.
25. **Owner 039.** The free-text reason and the note to families lack the no-health / no-pupil-names hint that 038 and 040 carry. Add it to FR-004.
26. **Owner 038, optional.** 002 (`:273-274`) says health data needs a separate spec to justify it. 038 could cite itself as that spec.
27. **Owners 038, 039 and 040.** "The direction" means director plus administrators in 039 and directors only in 040. Define the term in each spec.

## D. Shared design rules

28. **Owner: founder (proposed `.seg` design-system session).** 038 (`:479-480`) and 040 (`:429-430`) push the `.seg` ink-fill fix out of scope. 039 FR-040 forbids ink fills, and its list filters will likely use `.seg`. An amendment to 009 should own it, and all three specs should cite it.
29. **Owner: founder (Plannotator Inbox).** The office "needs attention" card pattern was never agreed:
    - 038: an escalated card first, plus "needs follow-up".
    - 039: a calm strip beside late registers, plus a phone card.
    - 040: a decision row on the director's home.
30. **Owner 005.** 038 (`:168`) and 040 (`:90`) both put their guardian Home card "above the child's day". Set the order in 005 FR-033: urgent request first.

Already consistent: no web drawers, uniform rows, the urgent line, «ردود الأولياء», child-specific items never in الرسائل, demo seed and demo mailbox, Android/iPhone parity.
