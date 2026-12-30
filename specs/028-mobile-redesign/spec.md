# Feature Specification — Mobile school office redesign

**Feature Branch** `codex/028-mobile-redesign` · **Created** 2026-12-15 · **Status** Draft · design v2 adopted 2026-12-16

**Input** Redesign the Arabic school office for Android and iPhone. Make daily tasks easy for staff with varied phone experience. Every lesson must open its dated session. Retain scanning in an unfinished past session and let senders choose recipients.

[Screen contract](screens.md) · [Interactive reference](../../design/mockups/028-mobile-redesign/index.html) · [24-screen gallery](../../design/mockups/028-mobile-redesign/screens.pdf)

Design v2 (16 December 2026) is the implementation baseline and adds FR-025–031 and SC-007–009. E01, the pupil progress report, is a separate exploration and is not delivered by this feature; its entry on the pupil profile is left out until feature 029 reaches the apps.

Download and open the HTML locally. The screen contract defines layout, labels, state transitions and review fixtures. The requirements below govern production behaviour where the walkthrough simulates a service or simplifies permissions. This handoff contains design and specification only.

## Clarifications

### Session 2026-12-16

- **How long after a class ends can its cards be scanned?** As long as the operator may still mark that register by hand: a teacher of record or effective cover until the correction window of 004 closes, directors and administrators until the register is submitted.
- **Is there a fixed time limit for late scans?** (amended 2026-12-18) Every scan is accepted for 24 hours after the scan window closes, whoever the operator is. Past 24 hours, only a selected-register scan by an operator who may still mark by hand is accepted. The 30-minute alert limit below is unchanged.
- **Do guardians get the arrival alert for a late scan?** Yes if it is only slightly late. An alert is sent for a scan accepted up to 30 minutes after scanning would normally close (class end, or the daily cutoff). Later scans record the mark with no alert.
- **Does late scanning apply to the web office?** Yes. One server rule for web, Android and iPhone.
- **Are 027's postponed phone scanner tasks part of this feature?** Yes, the entrance scanner, capability gating and parity (027 T038–T042) are delivered here.

### Session 2026-12-21

- **How is حسابي organised on the phone?** As a menu. Each setting opens its own page; the account page itself holds no choices and no Save button.
- **Can people change their name or email from the app?** No. Nothing lets a person edit them today: the school keeps the name and role, and the email is how they sign in. «بياناتي» shows them read only. Editing them needs its own spec.
- **How are the three Messages tabs laid out?** Like التواصل: the segment row is the page's only header, then one row of filter chips with a settings button and a create button. No page title, section heading or link repeats a segment. Private threads (المحادثات الخاصة) become a chip of الإعلانات. The cross-school group preview is not shown.

## User Scenarios & Testing

### User Story 1 — Find the right class and finish attendance (Priority P1)

A director sees what needs attention. A teacher sees their own lessons. Either can distinguish simultaneous classes and return to the same day after reviewing a register.

**Independent test** Use the reference week without a camera. Open Friday, return to Tuesday, complete one of four overdue registers and check all entry points.

1. **Given** Tuesday at 18:05, **when** the director opens Home, **then** two current classes and four overdue registers appear. A later lesson never counts as overdue.
2. **Given** Friday 18 December, **when** الفجر is tapped, **then** a full screen shows Friday's room, teacher, time and authorised roster. Back restores Friday. Tuesday's marks never appear there.
3. **Given** seven blank rows, **when** one is marked absent and one late, **then** filling the remaining five preserves both exceptions. Undo restores five blanks. Review, confirm and reopen show the submitted result and one fewer outstanding register.

### User Story 2 — Scan at reception or in one class (Priority P1)

A designated receptionist handles arriving pupils without knowing the timetable. The teacher can still finish an overdue register with cards.

**Independent test** Use authorised reception and teacher accounts, two active sessions and an editable past register. Compare the same card at both entry points.

1. **Given** one valid match, **when** reception scans, **then** only that blank row becomes present. Two distinct matches require a selection. Zero matches leave all rows unchanged.
2. **Given** an ended class outside the normal window, **when** staff explicitly open its editable register and scan a roster member, **then** only this register changes. The entrance never infers this expired class.
3. **Given** a submitted register, revoked permission, cancelled occurrence, invalid card or network loss, **when** scanning is attempted, **then** no new mark or false success appears.

### User Story 3 — Address an announcement safely (Priority P1)

A director or authorised teacher can tell exactly who will receive an announcement before committing it.

**Independent test** Start from Home, save two groups as a draft, reopen from Messages, switch to selected staff, edit after review and confirm.

1. **Given** a fresh announcement, **when** the author tries to review without choosing recipients, **then** the title and body remain and the picker is identified as required.
2. **Given** two groups sharing recipients, **when** reopened and reviewed, **then** both labels, recipient type and unique count are visible. Switching to one employee yields only that employee.
3. **Given** a changed grant or recipient set, **when** confirming, **then** stale approval cannot publish to the changed audience. Require a fresh authorised review.

### User Story 4 — Find a pupil, programme or balance (Priority P2)

Office staff can complete frequent lookups without passing destructive controls or scrolling through unused forms.

**Independent test** Search a group, open a pupil, inspect attendance, create a custom programme and recover from an empty fee search.

1. **Given** a pupil, **when** opening the profile, **then** attendance and schedule are immediately accessible. Opening management alone cannot change enrolment.
2. **Given** custom teaching days, **when** saving none, **then** the draft remains visible with guidance. Saving two days displays exactly those two in school order.
3. **Given** an overdue filter, **when** a name yields no match, **then** clearing the search restores overdue rows. Choosing all restores the full authorised list.

### User Story 5 — Review a school suggestion (Priority P1)

**Independent test** In Messages open صندوق الاقتراحات, inspect the oldest item, mark it under review, adopt it with a private explanation and check the answered list.

1. **Given** a director viewing unprocessed suggestions, **when** opening one, **then** the original text, sender, time and history are visible without a state change.
2. **Given** a draft decision, **when** attempting a blank reply, **then** the item stays open. Confirming a valid reply moves it once. A later correction requires a reason and retains both versions.
3. **Given** a staff member without director rights, **when** opening Messages, **then** the director queue and all its data remain private. Apply 030 to the member’s own submission and history.

### Edge Cases

Test concurrent submissions, daily registers shared by multiple occurrences, one-off replacements, school midnight, long Arabic names, absent camera hardware, inaccessible destinations, stale drafts after switching school, offline edits, and empty schools. Never substitute sample data, a different session or an unrestricted audience when data is missing.

## Requirements

### Functional Requirements

- **FR-001** Deliver the same school tasks, labels, grants, results and failure recovery on Android and iPhone. Apply Arabic RTL, localised strings, native back behaviour, scalable text, directional icons, accessible names and logical focus order. Preserve existing supported languages and system appearance modes.
- **FR-002** Provide the labelled bottom destinations and full searchable More directory in M01. Keep school, role, account switching and global people search reachable. Remove inaccessible actions and counts. Never drop an existing authorised destination because the sample omits it.
- **FR-003** Present current work before summaries. Derive dates, overdue status, next lesson, coverage and counts from the effective school schedule and attendance rules. Show a single accurate coverage message. Preserve teacher-specific home and family navigation.
- **FR-004** Show seven school-ordered days, real dates, selected day and publication context. List occupied intervals only, with one full row per occurrence, including partial overlaps. Preserve closures, exceptions, week navigation and actionable planning warnings.
- **FR-005** Every permitted dated session link opens its full screen with the exact occurrence and effective register. Preserve origin, day, filters and position on return. A recurring template without a date cannot record attendance. Explain unavailable or cancelled sessions.
- **FR-006** Outstanding registers open directly. Review a reminder with teacher, date, time and class before sending. Recheck eligibility, prevent repeated delivery on retry and refresh counts on submission.
- **FR-007** Follow M04 for upcoming, editable, overdue, submitted and unavailable states. Preserve existing daily-register rules and 004 permissions. Display the four statuses, unmarked count, bulk action for blanks only, undo and explicit review. Never submit blanks or empty lists.
- **FR-008** Preserve manual drafts across navigation and permitted offline use. Reconcile concurrent edits before confirmation. Preserve the submitted record and use attributed corrections with actor, time and reason. Refresh linked views without double submission.
- **FR-009** Offer entrance scanning without preselection and scoped scanning inside an eligible register. Require the school switch and current authority. Directors and administrators have school scope, teachers and effective cover have assigned scope. Other staff require an explicit school scanning grant. Scanning alone grants no roster browsing, submission, correction or arrival history.
- **FR-010** Use a real camera when available, request access on entry, prefer rear, allow camera choice, explain denial and offer retry or authorised manual entry. After a refusal the scanner MUST offer to open the phone's settings for the app, MUST NOT show a viewfinder or say it is ready for a card, and at the entrance MUST offer the day's registers. Stop on exit, background or authority loss. Retain no footage. Require connectivity and reconcile uncertain results before retry.
- **FR-011** At the entrance apply 020 lead, anchor and cutoff rules to the current school's effective roster and occurrences. Deduplicate by register. Follow M05 for zero, one or multiple matches. Revalidate at choice and acceptance.
- **FR-012** In an explicitly selected ended session allow scanning beyond its ordinary closing time while that register remains open for late attendance and the operator retains scoped rights. Show the late context. "Remains open" means the operator may still mark that register by hand. Never bypass opening time, the correction window, withdrawal, cancellation or submission. Never redirect a mismatched card to another lesson. The rule applies to the web office and both phone apps.
- **FR-013** An accepted scan marks only a blank row present. Preserve prior statuses, attribute the event and distinguish scans in history. Do not submit, release or change another row. Preserve 020 arrival notification preferences and deduplication. Send the arrival alert only for a scan accepted no later than 30 minutes after scanning would normally close. Rejected cards expose no unrelated identities.
- **FR-014** Keep inbox contents and compose action ahead of settings. Preserve drafts, private conversations, preferences, archive, sent items, unread state, acknowledgement and authorised read tracking under 005.
- **FR-015** Start with no audience. Offer only authorised choices in M07. Require explicit group types and nonempty restricted selections. Support Arabic-tolerant search, visible retained selections and clearing hidden targets on category change.
- **FR-016** Save audience, title and text in the editor's school-scoped draft. Allow incomplete drafts with a title. Require complete content and recipients for review. Editing and cancelling review never deliver.
- **FR-017** Show school, audience labels and type, deduplicated recipient count and message before explicit confirmation. Block empty or stale delivery, recheck access, retain the audience at send and prevent repeated publication. Keep private recipients confidential.
- **FR-018** Provide searchable groups and pupils, labelled counts, correct identity for duplicate names, dated session links and the profile hierarchy in M08. Restrict guardian details and contact to verified relationships and existing grants.
- **FR-019** Separate editing, optional photo and enrolment changes under management. Require an explicit action-specific confirmation naming the pupil for withdrawal or graduation. Preserve history and existing eligibility rules.
- **FR-020** Keep calendar sections accessible. Open programme creation and editing separately from the list. Validate explicit school defaults versus custom days, retain errors and refresh only after success.
- **FR-021** Present remaining, overdue subset and collected totals together, with currency and scope. Combine status and name search, distinguish no matches from no charges and open the correct account. Keep 006 ledger precision and permissions.
- **FR-022** Distinguish loading, empty, unavailable, stale and retry states. Retain permitted work and restore focus after sheets. On school or identity change clear visible prior context, stop capture and recheck all reads and actions.
- **FR-023** Keep existing workflows reachable where the walkthrough ends in a preview. Use fictional demonstration records and local demo delivery only. Production excludes simulated controls and desktop navigation aids.
- **FR-024** Reproduce the design and navigation of the [interactive reference](../../design/mockups/028-mobile-redesign/index.html) on both apps: screen composition and order, navigation structure and back behaviour, header actions, lists, cards, tags, tabs, sheets, spacing, shapes and type. Restyling today's screens is not enough. Depart from it only where a requirement here differs, where a simulated control stands in for a real one, or where platform accessibility or the school's palette and style require it, and record each departure.

- **FR-025 · M02/M04** Keep the five original destinations and full-screen register. In the home band show local date, time and, as icon buttons with accessible names beside the lesson line, the entrance action and the office's notification centre with its unread count; no full-width button for either sits in or under the band (*amended 2026-12-24*). Put the overdue count in a distinct amber row. Give live classes a shared interval, group, teacher, room and individual progress. Only authorised register readers see progress. Count only submitted registers as complete. Provide direct links to absent pupils, groups and the pupil directory. Update after every mark, undo, submission and return from scanning.
- **FR-026 · M04/M05** Show the remaining count and a progress indicator above the fixed action. Mark one pupil absent, fill remaining, undo, scan and reopen. Only blanks change. Undo must never erase a subsequent accepted scan. Review shows occurrence and all four totals before submission.
- **FR-027 · M05** Keep automatically resolved arrivals inside 020 windows. A scoped late scan requires current manual marking authority and an unsubmitted register. Respect the 004 teacher/cover correction deadline and director/administrator rule. Explain late context before capture. Through exactly 30 minutes after ordinary close, normal verified guardian alert eligibility applies. At +30 minutes and one second record attendance without an arrival alert. Use the daily cutoff when applicable. Never promise delivery. At 18:05 the 16:00 class shows that no arrival alert will be sent. This shared rule includes web. Retain the selected register on return.
- **FR-028 · M01/M08/M10** Restore search text, selected filter, tab, day and scroll position on Back. Normalize Arabic variants for service, pupil, group and fee lookup. Status changes preserve the query. A no-match result offers a clear action. Group More by task, keep all entitled services and preserve global search. A pinned action cannot obscure the last row. Revalidate on role or school change.
- **FR-029 · M06** Show صندوق الاقتراحات immediately beside Messages in More and as a separate entry in Messages. Never show private counts, authors, excerpts or activity outside the box. Navigation search can return the destination only. Opening it preserves the previous message folder. A director sees open items oldest first and answered items newest decision first. Reading changes no status.
- **FR-030 · M06** Show author, role, time, text, state and dated history inside the protected detail. قيد الدراسة is optional. Adoption or deferral requires a private explanation of 1–1000 trimmed characters. Adoption is a commitment. Confirm once, update both lists and retain history. A corrected decision additionally needs a reason. Check authority and freshness on every action. Preserve 030 author submission, unread responses, private history and eligibility settings on both apps. The walkthrough demonstrates the director side only.
- **FR-031 · M10** Label the school total and its scope above filters. Open a named pupil statement with charge, collected and remaining amounts from the selected result. Preserve exact minor units, existing receipt access and return filters. In the five-row fixture the totals remain 2,500.00 DZD outstanding, 1,200.00 overdue within that sum and 2,500.00 collected. Empty results cannot zero those totals.
- **FR-032 · M12** حسابي is a menu on both apps, under one top bar titled حسابي with no second heading. Rows in order: بياناتي, اللغة and المظهر (each showing the current choice), تفضيلات التنبيهات, الأجهزة المتصلة, then تسجيل الخروج. Each row opens its own page. بياناتي shows the sign-in email, then per school the name, role and school, read only, with a note that the school office corrects names. Picking a language or appearance saves at once and shows the outcome on that page; a refused save keeps the previous choice. الأجهزة المتصلة lists the account's live sessions as 015 FR-016 and holds تسجيل الخروج من كل الأجهزة with its confirmation (015 FR-017). Preserves 001 FR-010 and 009 FR-019.
- **FR-033 · M06** The three Messages segments share one layout on both apps, taken from التواصل: the segment row is the only header (no bar or title above or below it), then one row of filter chips, a settings button when the person may change something and a create button when they may create. الإعلانات: chips الوارد، المرسل، المسودات (composers only)، الأرشيف and المحادثات الخاصة (005 private threads); settings opens the inbox settings (FR-034), for editors only; create writes an announcement. صندوق الاقتراحات: chips بانتظار القرار and تم الرد for reviewers; settings opens «من يمكنه إرسال اقتراح» as its own page with its reason and save (030). No heading, ordering note or link repeats a segment, and the 031 cross-school preview is not shown.
- **FR-034 · M06** The inbox settings page (005 FR-017, FR-021) says what each part decides. Two sections, «استفسارات العائلات» and «الإعلانات العاجلة», each with a one-line purpose and two pickers, المسؤول and البديل, showing who holds the duty now or the 005 default (administrator, director as backup). «أسئلة الطلاب» lists the allowed age groups as rows with a remove button, an add row with two ages, and a line saying no student may ask when the list is empty. «تصحيح الإعلانات» is a switch with its purpose. One save for the page. The Messages settings button opens this page directly, only for those who may edit it; alert preferences live in حسابي (FR-032).
- **FR-035** Pulling a page down past its top never shows a gap or seam on either app. Where the page opens with a green hero or header band, the green and its pattern stretch to fill the pulled space; the band's text and actions keep their size and move with the pull, and the status bar stays legible. Pull to refresh keeps working and its indicator is visible on the green. With reduced motion the fill still stretches; nothing scales.
- **FR-036** A loaded screen is not fetched or blanked again merely because it reappears: on Back from a child screen, on returning to a tab or segment, and when a sheet or dialog closes. It reloads when its own inputs change (filter, date, search, subject), after a change the app itself sent to the school succeeded, when the person pulls to refresh or retries, and where an earlier requirement already asks for it (live counts, unread badges, conversation updates, periodic home refresh, return to the foreground). A reload after a change keeps the old content on screen until the answer arrives. A load that failed or was interrupted runs again on return. Kept data belongs to one sign-in, school, membership and role and is dropped with them (FR-022); access is still checked by the server on every read (001).
- **FR-037** Every screen that shows data loaded from the school supports pull to refresh on both apps, including its empty and failed states. Pulling keeps current content and unsent input, and never submits anything. Forms in progress, the camera scanner and pickers inside sheets are not refreshed this way.
- **FR-038** A page reached from another page is named once, in its top bar, on both apps: by its standing name (enrol, edit, import, absence, cover, call) or by the record it shows (pupil, guardian, teacher, group, timetable, week, membership). The body does not repeat that name as a heading, and the top bar is never left empty. *Added 2026-12-24.* On the pupil and teacher records the name sits in the header band and moves to the bar once the band scrolls away (048 FR-003).
- **FR-039** *(added 2026-12-29)* A list or page that failed to load MUST offer retry and MUST NOT show counts of zero for data it did not receive. A send or a publication is never repeated on its own.
  A list page's own add action is an icon in that top bar, never a button above the list. Every pushed page
  sits on the page ground colour.

### Key Entities

- **Suggestion** — Private school-bound original and dated decisions under 030. Only the current director role manages the queue.

- **Occurrence and register** — A dated lesson carries teacher, group, room, start, end and exceptions. Its register may be shared under a daily policy. A recurring group name alone identifies neither.
- **Attendance mark and scan event** — A pupil's current status and its attributed history, including source, operator, time and outcome.
- **Announcement and audience** — Editable content and selected scope, reviewed unique recipients, then a preserved delivery audience.
- **Pupil, membership, programme and fee position** — Existing school records and authorised summaries. No new financial or enrolment semantics.

## Success Criteria

### Measurable Outcomes

- **SC-001** On each platform at least four of five first-time staff, including less confident phone users, independently open the requested simultaneous class within 20 seconds and return to the same day.
- **SC-002** At least four of five complete the seven-pupil exercise with two exceptions in 60 seconds without help. All saved marks match the reviewed register.
- **SC-003** Across every M05 case on both platforms, zero wrong-register marks, duplicate effects or unauthorised disclosures occur.
- **SC-004** All five audience paths survive draft and review tests. No hidden or duplicate recipient receives a message. At least four of five testers can name the intended audience before confirming.
- **SC-005** Both platforms pass the M11 review matrix with no inaccessible action, clipped essential label or lost edit in the listed journeys.
- **SC-006** For every screen and sheet in the reference, a side-by-side comparison of each app with the prototype at 390 logical units shows the same composition and navigation, with every difference recorded and accepted by the owner.

- **SC-007** At 320, 390 and 440 logical units both apps must fit all primary actions, keep focus visible and announce written state changes. Verify RTL, enlarged text, keyboard, VoiceOver and TalkBack. Record side-by-side variations under SC-006.
- **SC-008** For each role and school, test no leakage through More, Messages, search, badges or notifications, including after switching school. Run the +30 boundary, revoked grant, repeated card and double decision tests. Zero extra writes or alerts.
- **SC-009** Reach any dated session in one tap from its row. From Messages reach the suggestion queue in one tap. Return from a filtered fee result without retyping. A reviewer must be able to explain why an expired entrance match and a scoped late mark differ.

## Assumptions

The director fixture sets layout priorities. Existing permissions and school settings govern actual content. Features 001–006, 009–015, 017–020, 022, 024 and 025 retain their domain rules except the explicit scoped late scan change. Use the 027 office and scanner work merged in #58. The phone tasks transferred to 028 remain here. Keep 030 suggestion access and settings. The optional 029 report preview has no native delivery commitment.

FR-012 specifically revises 020 FR-007 and the selected-register cutoff in the office design. The entrance remains time-bound. The implementation plan must reconcile the shared acceptance rule and its tests before enabling late scans. A visible button alone cannot authorise a scan. Web screen redesign (beyond the late context on the register's scan control), new communication channels and new attendance statuses are outside this handoff.
