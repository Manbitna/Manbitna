# Feature Specification: Desktop office records

**Feature** 058-office-records · **Created** 2026-12-29 · **Status** Draft specification, designs approved

The founder approved [round four](../../design/mockups/058-office-records/index.html) in Plannotator on 29 December 2026. The [review notes](../../design/mockups/058-office-records/NOTES.md) explain the changes. The English review bar, sample data and simulated actions belong only to the prototype.

Office staff need to identify a student, reach the right family member and correct a record without losing their place. This covers the Arabic desktop web views below, including narrower desktop windows. Phone layouts, native apps, family-facing reports and the contents of the three progress detail tabs are outside this change.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Correct a record in place (Priority: P1)

A director opens the [student overview](../../design/mockups/058-office-records/overview.png) from the roster or a [guardian profile](../../design/mockups/058-office-records/guardian.png) from the directory. They can correct a value where they read it.

**Why this priority** The old edit form changed the order of the fields and moved the rest of the record.

**Independent test** Open each profile at 1058 px. Compare [student editing](../../design/mockups/058-office-records/overview-narrow.png) and [guardian editing](../../design/mockups/058-office-records/guardian-narrow.png) with the same records at rest.

**Acceptance scenarios**

1. Given the four student values, when the director chooses تعديل, each value becomes the corresponding field in the same position. Save and Cancel take the place of Edit.
2. Given a guardian with no email, when staff enter an email and cancel, the original missing value remains. When they save a valid correction, both profile and directory agree after reopening.
3. Given a correction that needs a reason, when staff choose Save, they supply the reason before the change takes effect. Cancelling confirmation keeps their draft.
4. Given a guardian who has changed numbers, when staff expand phone history, the current and previous numbers, dates and verification states remain distinguishable.

### User Story 2 - Reach the right guardian (Priority: P1)

On [Family links](../../design/mockups/058-office-records/family.png), staff see contact priority and each guardian’s responsibilities for this child.

**Why this priority** Changing who gets the first call must never silently change who sees a bill.

**Independent test** Use two guardians with different permissions, one linked to another student. Exercise [permission editing](../../design/mockups/058-office-records/family-rights.png) and [contact ordering](../../design/mockups/058-office-records/order.png) separately.

**Acceptance scenarios**

1. Given two contacts, when staff move the second up and cancel, the original order remains. Saving the move updates the overview and call list. Permissions and the other child’s order stay unchanged.
2. Given a guardian who receives attendance notices, when staff change only fee visibility for a future date, current access stays unchanged until then. Both records show the same effective choice on that date.
3. Given a user who cannot see contact details, when they open any of the six views, neither a number, email nor a missing-email hint reveals restricted information.
4. Given a guardian who leaves the record during reordering, when staff save, the school keeps the current list and asks staff to review it again.

### User Story 3 - Find a family or group member (Priority: P2)

Staff search the [guardian directory](../../design/mockups/058-office-records/directory.png) or [group roster](../../design/mockups/058-office-records/group.png) and act on the right row.

**Why this priority** A clipped reference can make two unnamed guardians indistinguishable.

**Independent test** Use unnamed guardians, missing and unconfirmed numbers, all four account states and an empty former-students view.

**Acceptance scenarios**

1. Given an unconfirmed phone and another record without a number, when staff filter for unconfirmed numbers, only the first qualifies. Searching within the filter narrows the rows and updates the result count.
2. Given a roster with long names, when staff narrow the window, the guardian reference, relationship and row actions remain reachable. Selecting a row never opens its record.
3. Given a guardian without email, when an inviter chooses دعوة, the shared form asks for the email. On the roster the recipient is the guardian. A student invitation starts on the student's own profile.

### User Story 4 - Read the current period (Priority: P2)

Staff open the [progress summary](../../design/mockups/058-office-records/progress.png) from the student overview.

**Why this priority** The previous layout repeated the name and results before showing goals and teacher feedback.

**Independent test** Use a period with one unexcused absence, no evaluation, no repetition assignment and no teacher note.

**Acceptance scenarios**

1. Given this period, when staff open الحصيلة, the three results appear once. Missing evaluations and assignments are distinct from zero.
2. When staff change month, term or year, the heading, results, goals, feedback and print target follow the selected period. Navigation stops at the available boundary.
3. When staff open الغياب, الحفظ or التكرار, each retains its existing content and actions beneath the shared navigation.

### Edge Cases

- With no guardians, offer the permitted add action and omit the first contact. With one guardian, omit reordering. With multiple guardians, the first cannot move up and the last cannot move down.
- A failed save keeps the entered values and identifies the field or conflict. A revoked permission prevents the change and removes any newly restricted data.
- Long Arabic names, mixed-script values, dates and phone numbers retain their reading order. An unnamed guardian keeps the same distinguishing reference across views.
- A user who lacks an action sees no empty button or empty menu. A filter with no matches offers a way to clear the filter.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** All six views MUST follow the approved Waha desktop designs, with Arabic RTL navigation, one school-coloured header per page, labelled identifiers and the current section visible. At desktop widths from 860 px, the page MUST fit the window. Narrow the rail and gutters before stacking supporting sections. An icon-only rail MUST retain accessible names.
- **FR-002** The student header MUST group the avatar, photo action, student name, school number, enrolment status and date. Keep the permitted presence request and `دعوة` action visible in the header band. Put less frequent actions, including graduation and withdrawal, in the [anchored menu](../../design/mockups/058-office-records/overview-actions.png). Keep existing confirmation steps. The student record has no separate `أولياء الأمور` tab: on the overview, arrange the details (`البيانات`), guardians (`أولياء الأمور`), follow-up links (`المتابعة`), and tuition summary (`الرسوم`) as flat surface cards in a balanced 2-column RTL desktop grid (`البيانات` and `أولياء الأمور` in the main/start column; `المتابعة` and `الرسوم` in the side/end column), with the account status chip (plus resend and cancel when pending) inside `البيانات`. Requests carrying `?tab=guardians` MUST fall back to the overview tab so existing deep links keep working.
- **FR-003** Ellipsis actions MUST open the existing table-style dropdown beside the trigger. Keep it inside the window. Keyboard users MUST be able to open it, choose an action and dismiss it with Escape, returning focus to the trigger.
- **FR-004** Edit MUST use the app’s standard fields in the current value cells. Keep labels, order, card bounds and adjacent cards fixed. Edit birth date, sex, insurance, Latin name, and email (`البريد الإلكتروني`) inline on the student `البيانات` card via a top-end pencil icon button. On the guardian profile, remove the separate correction card (`تصحيح البيانات`): the `البيانات` card edits Arabic name and Latin name inline via a top-end pencil icon button, and the `التواصل` card has a single top-end pencil icon button that edits phone number (prompting for the audit reason only when the number changes), email, and contact language inline. Inline edit Save and Cancel controls on the student and guardian cards use icon buttons (`✓` / `✕`) with accessible labels. Keep guardian identity read-only in the header band. Retain the existing separate path for corrections outside these cards.
- **FR-005** Save and Cancel MUST replace Edit. Cancel discards the draft. Preserve spelling and diacritics. Validate changes and request any required correction reason at confirmation. Successful changes MUST appear wherever that record is shown.
- **FR-006** The guardian profile replaces the phone-only card with a `التواصل` (Communication) card holding the phone number, email, and contact language, all edited together through a single top-end pencil icon button (prompting for the audit reason only when the phone number changes, with no inline phone history block on the card). The header band holds the identity verification chip (with the verifier detail shown on hover/focus) beside the guardian's name, plus `اتصال` (with `contact_visibility`), `دعوة`, and `تسجيل تحقّق في المكتب` (shown only while the guardian's identity is unverified, opening a modal sheet rather than a permanent card; once identity is verified, unverified phone or child-link chips open the verification sheet directly). The account status chip (plus resend and cancel when pending) sits inside the `البيانات` card. Show each linked child with their relationship and child-specific permissions. Office verification under 002 FR-008 remains the only way to confirm identity.
- **FR-007** On the student overview `أولياء الأمور` card (no separate tab), family links MUST display contact order, reorder control, name or reference, relationship and its verification (with the verifier detail shown on hover/focus), permitted phone and account information, call and eligible invitation actions, overflow menu, and directly interactive permission toggle switches. Keep contact priority distinct from the student number.
- **FR-008** Authorised staff MUST be able to edit attendance notices, fee visibility and payer responsibility independently in place from either record using directly interactive toggle switches (`role="switch"`) with no separate edit state, submitting asynchronously on toggle without reloading the page and confirming via toast, using today as the effective date and a standard audit reason under 002 FR-007 (falling back to the full change page if a server refusal such as `NoPayerLeft` requires picking another payer). Keep full scheduled/custom-reason editing and payer-transfer rules on the link change page. Preserve existing payer rules, past records and prior charges.
- **FR-009** تعديل الترتيب MUST let staff move a guardian up or down, preview the numbered order and save or cancel the whole change. Apply the saved order together for that student from the time of confirmation. Preserve the previous order, actor, date and reason under 002 FR-007. Reject stale or incomplete lists without partially applying them.
- **FR-010** The guardian directory MUST distinguish identity, phone, phone confirmation and account state. The roster MUST give the list the available width, show guardian and relationship separately, and offer one add-student action. Keep the teacher, meeting days and capacity together. Retain group switching, management and teacher actions.
- **FR-011** Both lists MUST put view counts, search and applicable filters together in RTL order. Keep column choice and print at the opposite end. Preserve 046 and 056 selection, sorting, saved columns, search and printing rules. Use uniform 56 px desktop rows. Keep actions reachable when controls wrap.
- **FR-012** Individual invitation buttons MUST read دعوة, including when email is missing. On the desktop guardian and student profiles, the `دعوة` button sits in the page header band and the account status chip (with resend and cancel when pending) sits inside the details card; other person records keep the full-width record action inside the account section. Follow 057 for eligibility, preselection, missing email, pending invitations, role, bulk actions and delivery.
- **FR-013** Progress MUST retain the four destinations, period controls, student identity, learning unit and print action. On the office desktop summary show the selected period alone. Separate excused and unexcused absences and deducted points. Show memorisation, repetition, goals and teacher feedback, with recognition and homework expandable. This overrides only the on-screen previous-period comparison in 029 FR-001 for this summary. Preserve report calculations, printed content and detail tabs.
- **FR-014** Recheck school, role, current relationship and grants on every read and change. Neither a new placement nor a saved view grants access. Keep restricted contact details out of search, print, previews and invitation hints. Preserve history for all corrections.

### Key Entities

- **Student and guardian records** hold identity and contact facts with separate verification and account states.
- **Guardian link** holds the relationship, priority and three independent responsibilities for one child over time.
- **Group membership and progress period** determine the roster and the results for the selected interval.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** All six pages fit at 860, 960, 1024, 1058, 1068, 1120, 1180, 1280 and 1400 px with no clipped primary actions or page-level horizontal scrolling.
- **SC-002** Across those widths, entering and cancelling edits moves every measured card, field label and value cell by 0 px. No additional profile field appears.
- **SC-003** In the two-child test, all three permission changes and a priority swap affect only the selected relationship or student. All rejected and cancelled saves leave the original records intact.
- **SC-004** In the directory and roster fixtures, every count matches its results, every row keeps its height and every invitation targets the expected person. Restricted-role checks expose zero protected contact values.
- **SC-005** At 1058 × 960 px the current period’s three results, goals and teacher feedback are visible without scrolling for the approved empty-state fixture. The three detail views retain all existing actions.

## Assumptions

The scope is the desktop office experience for users with existing grants. The mockups use fictional records and demonstrate placement. Existing rules in 001–003, 012, 019, 024, 027, 029, 038, 045, 046, 049, 056 and 057 continue to apply except for the explicit summary change above. Priority history follows the existing guardian-link audit rule even though the mockup saves the order immediately. No new delivery channel, account role or school-wide permission is proposed.
