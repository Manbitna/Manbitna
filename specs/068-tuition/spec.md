# Feature Specification: Monthly tuition from billing to reconciliation

**Feature Branch**: `worktree/tuition-flow-mockups`

**Created**: 2027-01-01

**Status**: Draft for review

**Input**: Directors and finance officers need to bill pupils, collect one child at a time, follow up with families, correct mistakes and explain the figures at month-end.

**Design reference**: [Interactive desk](../../design/mockups/068-tuition/index.html) · [Round 12 notes](../../design/mockups/068-tuition/NOTES.md) · [Screens and print samples](../../design/mockups/068-tuition/)

A family pays December tuition on 3 January. The payment reduces the family’s December debt and appears in January’s cash receipts. The desk labels the **billing month** and **transaction dates** separately so staff can explain the difference.

## Clarifications

### Session 2027-01-01

- The founder chose email **on by default** for verified payers for monthly tuition reminders only. A payer can turn it off. This exception to [050 FR-004](../050-email-notifications/spec.md) leaves other email defaults unchanged.
- The [payment form](../../design/mockups/068-tuition/payment.png) starts with one charge. The officer chooses any further charges and their amounts. This replaces the oldest-first desk suggestion in [006 FR-007](../006-family-tuition/spec.md). An unallocated remainder still needs review.
- Scheduled reminders are a narrow exception to the individual contact rule in 006 FR-014. A manual message still needs the sender's confirmation. The approval queue replaces the suggested message to the director for an over-limit adjustment.

## User Scenarios & Testing *(mandatory)*

Priorities order the design walkthrough. All six stories are required for release. Existing controls for adjustments, refunds and reconciliation remain in force throughout.

### User Story 1 - Prepare the month's charges (Priority: P1)

Finance previews who will be billed and resolves gaps before posting. This comes first because a duplicate or missing charge affects collection and every reminder.

**Independent test** — Use two classes with overlapping enrolments, one previously billed pupil and one pupil without an accountable payer.

**Acceptance scenarios**

1. **Given** a fee of 5,000 DA and two eligible unbilled pupils, **when** finance previews the month, **then** the proposed total is 10,000 DA. Already billed and blocked pupils appear separately with reasons. Cancelling leaves accounts unchanged.
2. **Given** the same enrolments, **when** two officers confirm overlapping batches, **then** each pupil receives the monthly charge once. Each officer sees what posted and what was skipped.
3. **Given** a 5,000 DA individual fee, **when** staff split it into 2,000 and 3,000 DA with different due dates, **then** each part can be paid separately and the statement totals 5,000 DA. A split totalling 4,999 DA is refused.

### User Story 2 - Collect for the child at the desk (Priority: P1)

An officer can accept a partial payment without accidentally paying a sibling's older bill. Families need a receipt they can check before leaving.

**Independent test** — Start with [three children](../../design/mockups/068-tuition/student-picker.png) whose balances are 3,000, 5,000 and 1,500 DA. Search by their payer, then narrow by class.

**Acceptance scenarios**

1. **Given** Rim's 3,000 DA balance, **when** the officer enters 1,725 DA, **then** the form shows 1,275 DA remaining. After confirmation her siblings still owe 5,000 and 1,500 DA. A later slider movement can reach the exact 1,275 DA endpoint.
2. **Given** Rim alone in the draft, **when** the officer chooses Sara from the [picker](../../design/mockups/068-tuition/picker.png), **then** Sara starts at zero. «إضافة آدم منصوري» adds the last child directly at zero. Removing Sara preserves the other amounts. Closing the picker changes nothing.
3. **Given** 3,000 DA for Rim and 2,500 DA for Adam, **when** the officer confirms twice after a delay, **then** finance sees one 5,500 DA payment and two numbered receipts totalling 5,500 DA.
4. **Given** an open charge for Adam, **when** staff enter 4,000 DA against Rim's 3,000 DA, **then** review shows 1,000 DA as unapplied credit and warns that another charge could take it. Only explicit confirmation leaves that credit with the paying adult.
5. **Given** a parent paying an advance of 2,000 DA before next month is billed, **when** staff confirm it from the payer account, **then** the account shows a 2,000 DA credit and one credit receipt without a guessed child or period.

### User Story 3 - Reach each family through the right channel (Priority: P1)

The director sees who needs paper and who will receive an automatic reminder. A family that has paid should stop getting requests.

**Independent test** — Use the [reminder register](../../design/mockups/068-tuition/reminders.png) with eight pupils owing tuition. Three share one payer account. Five have accountable payers without accounts.

**Acceptance scenarios**

1. **Given** the default schedule, **when** 1 January arrives, **then** the register counts three electronic pupils and five paper pupils. The shared payer receives one inbox item, one email to their verified address and push according to preference. No further reminder is due on 2 January.
2. **Given** two current payers with accounts for one pupil, **when** one disables email and the other disables push, **then** both get an inbox item, only the second gets email and only the first is eligible for push. Neither creates a flyer.
3. **Given** a partial payment on 9 January, **when** the 10 January reminder runs, **then** only outstanding tuition remains eligible. If the last balance clears before dispatch, pending deliveries stop. No scheduled reminder runs after the final selected day.
4. **Given** five eligible paper pupils, **when** the director previews [the flyers](../../design/mockups/068-tuition/flyers.pdf), **then** two A4 sheets contain five slips. A 5,000 DA fee with a 500 DA discount and 1,000 DA payment shows 4,500 DA tuition, 1,000 DA paid and 3,500 DA due.
5. **Given** a cancelled print or a newly linked payer account, **when** staff reopen the list, **then** cancelled slips remain pending and the newly linked child leaves the paper queue. Confirming a selected batch marks only those slips printed.

### User Story 4 - Decide discounts, waivers and charge corrections (Priority: P2)

Staff can explain a reduction at the counter. The director can decide larger requests without accepting money against a provisional balance.

**Independent test** — Set the officer limit to 1,500 DA. Try a mixed adjustment from payment and a separate correction from the account.

**Acceptance scenarios**

1. **Given** two children, **when** finance discounts one by 500 DA and waives the other's remaining 1,000 DA with a reason, **then** the combined amount equals the limit. Review shows each revised balance. Cancelling posts nothing.
2. **Given** 2,000 DA already paid on a 5,000 DA charge, **when** the officer requests a waiver of the remaining 3,000 DA, **then** only a request is saved. Approval clears the balance, preserves the earlier receipt and issues no new payment receipt. Rejection preserves the 3,000 DA due.
3. **Given** two reductions of 900 DA each, **when** they are submitted together, **then** both require director review. The director can decide each separately. A payment received while a request waits forces a fresh review of the affected line.
4. **Given** a director reviewing a charge recorded 500 DA too low, **when** they approve the increase with a reason, **then** the statement shows the original fee and a linked 500 DA increase. A later decrease cannot reduce the balance below zero.

### User Story 5 - Account for credit, refunds and mistakes (Priority: P1)

A family can see where its advance went. Staff can distinguish money returned to the payer from an error in the original entry.

**Independent test** — Start with 1,500 DA of unapplied credit and a separate transfer recorded in error.

**Acceptance scenarios**

1. **Given** the advance, **when** 500 DA is applied to an eligible charge and 700 DA is returned in cash, **then** credit ends at 300 DA. The refund has a voucher. Applying credit creates no new cash receipt. A second refund of 301 DA is refused.
2. **Given** a transfer recorded as 4,000 DA instead of 3,500 DA, **when** finance reverses it with a reason and records its replacement, **then** the original stays visible as reversed, the replacement has its own number and net receipts are 3,500 DA.
3. **Given** a guardian allowed to see one child's charges, **when** they open the statement or follow a forwarded link, **then** they see that child's permitted amounts only. They cannot open another payer's receipt, credit or other children's records.

### User Story 6 - Reconcile the day and reproduce a closed month (Priority: P2)

Finance must trace a difference to a transaction. The director needs to reproduce figures already issued to the school.

**Independent test** — Compare a day with both payment methods against [a closed month](../../design/mockups/068-tuition/closed-month.png) and a [report with a later correction](../../design/mockups/068-tuition/report.pdf).

**Acceptance scenarios**

1. **Given** 38,000 DA cash and 20,000 DA transfers received, a 1,000 DA cash refund and a 2,000 DA transfer reversal, **when** staff reconcile, **then** cash nets 37,000 DA, transfers 18,000 DA and the total is 55,000 DA. Every component opens its source records.
2. **Given** December closed at 90,000 DA, **when** the director approves a 500 DA charge increase in January, **then** the December report still shows 90,000 DA with a separate correction. January outstanding increases by 500 DA. Cash changes only when money moves.
3. **Given** a selected class and period, **when** staff print selected rows, **then** only those rows contribute to the printed totals. Clearing selection prints all matching records. Changing period clears hidden selections.
4. **Given** a 1 December to 31 January range, **when** staff filter to bank transfers, **then** the two monthly subtotals add up to the filtered total. A start date after the end date produces an inline error and preserves the prior results.

### Cross-cutting acceptance scenarios

1. **Given** a school with Arabic-Indic digits and a finance officer without contact permission, **when** the officer filters a class on each supported device, **then** balances use school digits, the search accepts variant Arabic spelling and no phone number appears in suggestions, exports or results.
2. **Given** identical names in two schools, **when** a role expires after a document preview, **then** reopening, downloading and assistant access fail for that role. The other school sees no change or new notification.
3. **Given** 1,500 DA credit, **when** two desks simultaneously try to refund 1,000 DA each, **then** exactly one succeeds. The other sees 500 DA available. The audit history names the successful actor and records the reason.
4. **Given** an email failure after successful push and inbox delivery, **when** staff inspect the register and the email retries, **then** only email retries. If the payer has opted out in the meantime, the retry is skipped. Demo execution reaches only the demo mailbox.
5. **Given** the director changes reminder days from 1, 10 and 20 to 5 and 15 on the 8th, **when** staff reopen the register, **then** it shows the 15th as the next date. No reminder runs for the 5th or 10th. Pausing cancels the 15th.
6. **Given** a director using the assistant, **when** they preview a batch or adjustment and cancel, **then** the same amounts appear as on the desk and no record posts. Confirmation after a permission change fails.

### Edge Cases

- A payer loses access between scheduling and delivery, or between opening a statement and downloading it. Recheck access at each boundary and remove unavailable details.
- A pupil has a payer without a login. Staff can still collect and print. If nobody is accountable, show the assignment problem before billing. Never assign a debt to a guessed guardian.
- Two pupils share a name, a payer belongs to two schools, or a child changes class. Preserve distinct identities, school boundaries and the original billing context.
- A zero-fee month, an empty search and a month with no posted fees each need a distinct explanation. Never divide by zero or mark an unbilled month fully collected.
- A failed print, missing email address or offline device must leave a visible next action. Retrying one channel must not repeat another.
- A withdrawal affects future billing according to an approved decision. Historical payments, receipts and prior class assignments remain attributable.

## Requirements *(mandatory)*

### Functional Requirements

#### Who can do what

- **FR-001** The desk MUST show the active school and role. A director, finance officer or administrator needs the school's tuition permission to work with accounts. A job title alone grants nothing. Only the director sets reminder days, decides above-limit requests and approves corrections to closed periods. The director or finance officer sets the school's approval limit. All three authorised roles can print the register and family slips.
- **FR-002** Every read, action, search suggestion, count, notification, print, download and shared link MUST check the current school, role, grant and applicable relationship. Never infer siblings from names, addresses or phone numbers. Contact details require separate permission. Teachers and temporary cover staff gain no financial access from teaching. Tuition cannot expose or change teacher pay.
- **FR-003** Apply [002](../002-student-family-records/spec.md) and 006 payer rules. Bill one accountable payer by effective priority at the start of the period. Any verified current payer for that child may pay. Identify the actual payer before allocating, asking when ambiguous. A second payer never acquires the first payer's receipts, credit or unrelated children. A change of payer preserves the original billing and payment identities.
- **FR-004** A payer MUST see their own statement, transactions, credit and receipt sets, with the charges they may currently see. A non-paying guardian explicitly granted charge visibility sees only that child's charges, adjustments and allocated amounts. Revocation removes access through old links too. Keep historical financial evidence available to authorised staff.

#### Finding the right work

- **FR-005** Provide the six sections التحصيل, التذكيرات, التسويات, المطابقة, التقارير and الإعداد in the standard office tabs with overflow. Put each tab's actions in its header. Use the normal navigation and dismiss controls without another back button. Group each figure with its label. Keep action icons in the school colour and dismiss neutral. Give icon controls Arabic accessible names, keyboard focus, tooltips and at least 44 × 44 targets. Use words for decisions that post or send. Avoid combining a decorative icon and text inside a button.
- **FR-006** Use the [shared data view](../046-data-views/spec.md) and saved column and sort choices from 056. Place the period above counted views. Keep search, filters, print and selection in their standard positions, with the filter sheet and active chips on phones. Support sorting, clearing filters, multi-selection and returning to the same results. Show up to five counted views, with additional statuses in filters. Clear selections that would silently include rows outside the scope.
- **FR-007** Default collection and reminders to the school's current billing month. Provide previous and next month, closed months and next-month preparation. Show billed tuition after adjustments, applied payments and credit, percentage covered, balance, distinct pupils owing and pending paper follow-up. Label whole-month figures separately from filtered results. Link directly to the corresponding register.
- **FR-008** Let staff find a charge by pupil, payer or admission number and by phone only with contact permission. Match Arabic spelling variants and diacritics without changing the saved name. Support class, family, term, unpaid, partial, overdue, paid and waived filters. Offer the pupil's balance, payer statement and collection action from the pupil record. Preserve individual overdue contact by call or editable message with explicit send confirmation.
- **FR-009** The collection picker MUST show only open balances in scope. Show the month once, align search with class, put class and available payer under the pupil's name and align remaining amounts in a separate column. Identify individual fees and instalments. Selecting the row or payment icon opens that charge. Filtering the picker leaves the desk filters intact. Explain empty results and offer a way to clear filters.

#### Setting charges and collecting money

- **FR-010** Finance MUST be able to set the positive monthly amount, due day (1–28) and effective period for a group or programme. Preview pupils, accountable payers, exceptions, amounts, due dates and totals before posting. Surface missing payers and overlapping schedules. Exclude duplicates and unresolved rows. Require a new preview if a change affects the proposed charges. Subsequent rate changes apply prospectively.
- **FR-011** Allow a dated individual charge or opening balance per child and payer, with description, period and source reference. Each instalment has a positive amount and due date. Instalments replace the unsplit amount for collection. Require an exact sum. An existing charge changes only by a linked adjustment.
- **FR-012** Start a payment against a charge with that charge alone and its remaining balance. From the payer account, also allow an advance without a charge. Show the full advance as credit and require confirmation. Show the payer and charge period. Exclude settled, already selected and ineligible charges. With multiple options, open a picker and add the tapped row immediately. With one option, name the child or specific fee on the button and add it directly. Hide the action when none remain. An added line starts at zero. Removing it also drops its draft adjustments. Never redistribute other lines.
- **FR-013** Each line MUST show the amount due, editable amount received, slider and resulting balance. In DA the slider stops at zero, multiples of 100 and the exact outstanding endpoint. Arrow keys move to the next stop in the indicated direction. Exact typed amounts retain currency precision, including values between stops. Update the total and all balances together. Reject negative, invalid and over-precision values. Excess typed above a line's balance is visible credit. No slider can assign more than the balance.
- **FR-014** Default to cash and today in school time. Offer transfer, editable payment date and optional reference. Show details on transfer and on demand for cash. Require a valid open posting date no later than today. Review identifies payer, charges, prior balance, changes, allocations, remainder, credit, method, date, reference and total. Require express confirmation to leave credit while another eligible charge could take it. Exclude unchanged zero lines from posting. Reject a zero total unless the submission contains only adjustments.
- **FR-015** The amount received MUST equal allocations plus new payer credit. Each line shows its received amount and the share applied to that charge. Post the reviewed payment and permitted adjustments together once or leave everything unchanged. A retry of the same submission returns the original result. Refuse changed content under the same submission. If permissions, balances, period or approval limits changed, explain what changed and require renewed review. Never display success while the outcome is unknown.
- **FR-016** Preserve 006's unified receipt format. Issue one immutable, sequentially numbered school receipt per pupil receiving funds and a separate one for unapplied credit. Show the set together. Use actual payer, original pupil, group and billed period where applicable, amount in figures and words, method, date and reference. Mark copies and reversals. Reprints keep the original numbers and details. A print failure offers reprint without repeating payment. No new money means no payment receipt.
- **FR-017** The payer account MUST show charges, approved changes, allocations, payments, refunds, reversals, remaining balances and available credit with source records. Print a family statement with names, totals, printer and time. Applying existing credit requires an eligible charge, an explicit amount within both balances and confirmation. Leave any remainder available.

#### Adjustments and corrections

- **FR-018** From the account or adjustments tab, allow a fixed discount, waiver of the remaining balance, increase or decrease with amount, reason and approver. From payment, let staff keep, discount or waive each selected line with a shared reason. Show before and after per line. Cap reductions at the outstanding balance and preserve earlier payments. When a reduction lowers the amount due, lower the suggested payment to fit and display the revised total before confirmation. Never turn a reduction into an automatic refund or credit.
- **FR-019** Compare the sum of adjustment amounts in a submission with the school limit, without offsetting decreases against increases. At or below it an authorised officer may approve open-period changes. Above it, a non-director submits the adjustments for review **without recording a payment**. Show the pending state, limit and next step. A fully waived draft records only adjustments.
- **FR-020** The adjustments tab MUST distinguish pending, approved and rejected items. Show requester, reason, date, original and proposed amounts and affected account. Only the director decides queued items, individually, with an attribution and rejection reason. Preserve the original submission total. Recheck each balance and block obsolete or repeated decisions. Show the outcome to the requester. Approval never captures a previously drafted payment.
- **FR-021** Refunds record money returned outside the product. Review the payer, available credit, positive refund amount, method, date, reason and resulting credit. Require confirmation and issue a numbered refund voucher linked to the source credit. Refuse amounts above available credit. To return a valid payment already allocated to a charge, first release the amount to credit with an approved linked allocation correction. Show the resulting amount due and require a separate discount or waiver if the debt is forgiven. Reversals correct erroneous entries. Never count the same outflow as both reversal and refund.
- **FR-022** A reversal MUST link to the original payment, restore its allocations, withdraw its unused credit and mark all associated receipts reversed. Require actor, time and reason. Block a second reversal and explain any credit already applied or refunded that must be resolved first. Any replacement is a separate linked payment. Preserve the original in statements and reports.
- **FR-023** Record financial changes, approvals, schedule and limit changes, prints and exports with school, actor, time, scope and reason where applicable. Keep original values and linked corrections. Use exact school currency minor units. Protect billing, allocation, credit use, refunds, approvals and corrections against concurrent or repeated submission. A losing attempt sees the current balance and cannot spend the same credit twice.

#### Reminders and paper distribution

- **FR-024** In settings, the director MUST see and change the school's monthly reminder days independently of the tuition due day. Default to the 1st, 10th and 20th, once on each selected school-local date. Allow distinct days 1–28 and pausing. Preview the next dates and message before saving. Changes affect future occurrences only. Do not replay missed dates or resend today's reminder when settings change.
- **FR-025** At each occurrence, include only posted monthly tuition for the current open month with a positive adjusted balance. Count partial payments and approved credit allocations. Exclude settled or fully waived charges, unposted previews, unrelated fees and past months. Pending requests have no financial effect. Never describe a balance as overdue before its due date. Recheck eligibility just before each delivery and retry. A charge posted after the day’s run waits for the next selected date. Stop on settlement, closure, loss of eligibility or expiry of the scheduled day.
- **FR-026** For each eligible pupil, find every current verified payer with an active account for that school. Group across siblings by school, payer and scheduled occurrence. Each payer gets at most one inbox item and one email per occurrence, with push to eligible devices under 037 and 041. A second payer may get their own reminder for the same pupil. Never reveal one payer to another. Send nothing to a guardian solely because they can see charges.
- **FR-027** Every eligible account gets an in-app reminder. For the tuition category, push and email default on independently. Email requires a verified sign-in address. Honour existing explicit opt-outs and later preference changes, including on retries. Show both switches for the relevant school role on all supported preference surfaces. A missing address, disabled channel or failed delivery does not make the pupil a paper recipient. A child moves to paper only when no eligible payer account remains.
- **FR-028** Follow the [tuition notification wording](../050-email-notifications/contracts/content.md). Identify the school and billing month and ask the payer to visit the finance office. Use the school name as push title and the reminder line as email subject. For January the line reads «نرجو زيارة مكتب المالية بالمدرسة لتسديد رسوم جانفي 2027.» Include the school identity, statement link and notification preferences in email. Explain how to disable reminders without claiming the payer opted in. Keep child names, amounts, adjustment reasons, contact details and other family information out of email, inbox previews and push. Opening the link requires sign-in and current access to the correct school statement.
- **FR-029** The reminders tab MUST show the next scheduled date or why none remains, channel previews and one row per eligible pupil. Include class, route, last attempt and status. Count pupils once regardless of siblings, instalments or multiple payers. Separate pupil totals from delivery counts. Distinguish pending print, printed, scheduled, sent, skipped and failed. For mixed outcomes expose channel detail to authorised staff without exposing private contact details. Show a failed attempt and retry only eligible failed deliveries. Never claim that a sent message was read.
- **FR-030** A pupil with outstanding tuition for the current open month and no eligible payer account belongs on the paper list. The electronic schedule does not limit when staff can print. Group by class, search by pupil and select individual pupils or all matching pending slips. The register printer prints the list. The header's flyer action shows the slip count and previews separate family slips. Recheck class, account links, balance and permission at generation. Flag changed or removed rows and refresh before printing.
- **FR-031** Print one slip per pupil for the billing month, up to four per portrait A4 sheet, with cut lines and no split slip. Include school mark and name, pupil, class, month, tuition after approved adjustments, amount already covered, remaining price and where to pay. Sum instalments once. Keep reasons, contact details and sibling information private. Make amounts legible in monochrome and provide a fold-before-distribution prompt for staff.
- **FR-032** Preview, download and cancellation MUST leave print status untouched. Ask staff which slips printed successfully. Record pupil, month, amounts, staff member and time. Offer explicit reprint from printed history. If the balance changes but remains positive, flag the previous slip as outdated and make a corrected slip available. Keep prior print evidence. A settled pupil leaves pending work.
- **FR-033** Monthly reminders are the new payer notification event. Use the existing inbox, push and email safeguards in 037, 041 and 050, including delivery preferences, duplicates, capacity and sign-in priority. Show adjustment requests and outcomes in the work queue. No new push or email for internal edits, prints, approvals or report views. In demo schools keep every outbound attempt in the demo mailbox and use fictional samples only.

#### Reconciliation, history and documents

- **FR-034** In reconciliation and reports, use the progress screen's period control above the data view. Offer today, month, school term and inclusive custom dates with school-local boundaries. Label the transaction date basis. Disable unavailable steps, reject reversed ranges, and preserve the chosen dates when switching between reconciliation and reports. Filter by method, transaction type and family. Show the source receipt set, reversal or refund voucher for each row.
- **FR-035** Show gross receipts, refunds, reversals and net for the same scope. Net equals received minus refunds minus reversals posted in that range. Count each payment once regardless of its receipt count. Include new credit in money received. Exclude later credit allocation, fee changes, waivers and non-cash corrections from cash movement. Show net by cash and transfer under a single month and compare months only when the range spans several months. Partial months use only selected dates.
- **FR-036** Make the fee ledger, receipt list and outstanding family balances available for month-end. Use [007 FR-009–013](../007-teacher-pay-month-close/spec.md) for closure authority and period status. Show a compact closed-month summary with collected and outstanding amounts under their labels and a direct report action. Block backdating, generation and scheduled reminders for closed months. An old debt remains payable from the payer account. A later payment carries its actual open-period payment date.
- **FR-037** Any correction affecting a closed period requires recorded director approval even below the limit. Show the original record, reason, difference and proposed posting date. Post the linked correction in an open period. Reproduce the original closed figures on demand and show subsequent events separately, with dates and source references. Never fold later receipts or corrections into a previously closed total.
- **FR-038** For [PDFs](../045-printable-documents/spec.md), follow the student and group list format with school letterhead, document title, period, filter scope, column labels, page numbers and applicable totals. Honour visible columns, selection and sort order while retaining required financial identifiers. Print all matching pages when nothing is selected. Keep headings with rows and show who printed and when. Use the school's app typography, including Noto Kufi Arabic and IBM Plex Sans Arabic for Waha. Preserve the separate 006 receipt and family statement layouts.
- **FR-039** Provide the same tasks, amounts, validation and access rules on web, Android and iPhone. Use the school's language, RTL reading and focus order, digit and date style, currency, branding and timezone on screen and paper. Keep mixed-script references readable. Support keyboard, touch and screen readers, including an exact-entry alternative to dragging. All actions must remain reachable with large text and the phone keyboard open. Have an Arabic-speaking school user review receipts, notifications, errors and flyers before release.
- **FR-040** Maintain [director assistant parity](../026-mcp-server/spec.md) for tuition actions, reports, reminder previews, schedule changes and approval decisions. Enforce the same school, grants, reasons, explicit review and duplicate protection. A print preview cannot confirm physical distribution. Approved operator access remains subject to constitutional scope, expiry and attribution.

### Key Entities

| Record | What it explains |
| --- | --- |
| Fee schedule and billing batch | Which pupils, rates, due dates and exceptions applied for a period. |
| Charge and instalment | The pupil, accountable payer, period, source, original amount, adjustments and open balance. |
| Payment, allocation and receipt set | Who paid, when and how much, which charges it covered and which numbered documents were issued. |
| Payer credit and refund voucher | The source and remaining value of an advance, later allocations and money returned. |
| Adjustment request and decision | Requested changes, combined amount, before and after balances, requester, approver, reason, status and time. |
| Reversal and replacement | How a correction relates to the original payment and receipts. |
| Reminder occurrence, delivery and print record | The pupil's eligibility, which payer and channel were eligible, what happened and which slip version staff confirmed. |
| Closed period and subsequent entry | What the school reported at close and how later events changed current balances. |

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** In a walkthrough, at least four of five school staff find a named pupil, record a 1,725 DA partial payment and locate the correct receipt within 90 seconds without help. No unselected sibling's balance changes.
- **SC-002** In the eight-pupil example, all five paper pupils receive exactly one correctly priced slip each across two sheets. The three siblings produce one reminder per enabled channel for their shared payer on each eligible date. Replaying a run produces zero duplicate messages.
- **SC-003** Across the sample payments, credits, refunds and reversals, every allocation and receipt set reconciles to the minor unit. Every duplicate or competing submission leaves a single valid result. No rejected or pending adjustment changes a posted amount.
- **SC-004** A finance officer reproduces the 55,000 DA example, identifies its two source deductions and prints the scoped report in under five minutes. Reopening the closed example after a correction reproduces every original amount.
- **SC-005** Across two schools, unrelated children, split payers, charge-only guardians, revoked roles and expired cover, no unauthorised name, count, balance, document or delivery is exposed.
- **SC-006** At least four of five staff correctly identify which reminders need printing and the next electronic date without help. An Arabic-speaking reviewer can read every amount and identify the correct pupil and month on all sample documents in monochrome.
- **SC-007** The same six scenarios on web, Android and iPhone yield identical balances, permissions and document contents. All primary actions are reachable without horizontal page scrolling at a 360-pixel phone width.

## Assumptions

- **Scope.** This specifies the tuition desk and the payer's reminder-to-statement journey. Cash and transfers happen outside Manbitna. Online checkout, bank payouts, automatic penalties, recurring sibling discounts, new collection channels and teacher payroll changes are out of scope.
- **Proposed defaults.** The mockup uses days 1, 10 and 20, a single combined approval threshold with individual director decisions, and named paper slips for authorised tuition staff. The 5,000 DA rate, 1,500 DA approval limit and January dates are examples. Schools configure their own terms. The 100 DA step applies to the pilot currency. For other currencies use the school’s configured positive step in whole minor units and keep exact entry available.
- **Dependencies.** Existing identity and relationship rules (001–002), tuition and close (006–007), design, demo and school styles (009, 010, 012), mobile and assistant parity (017, 022, 026), notifications (037, 041, 050), printable documents (045) and progress periods and list behaviour (029, 046, 056) apply except for the explicit changes above. Real period locks depend on 007. The mockup's locked sample is illustrative.
- **Data and rollout.** Reuse existing pupil, class, payer and verified address records. Delivery status and print history let staff prevent duplicate contact and correct stale slips. Keep these records within school retention and audit rules. Preserve existing charges, receipt numbers, explicit notification choices and historical totals when the new desk opens. No retroactive reminder run.
