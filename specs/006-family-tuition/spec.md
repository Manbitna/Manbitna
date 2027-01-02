# Feature Specification: Family Tuition, Payments and Receipts

**Feature Branch**: `006-family-tuition`

**Created**: 2026-11-30

**Status**: Planned (receipts milestone planned 2026-12-15, not built)

**Input**: Converted from `docs/Manbitna-Product-Spec.md` section "Family tuition · الرسوم
الدراسية", the tuition rows of the illustrative DA table, step 3 of "The day the pilot should
handle", and the Arabic director brief ("مراجعة الرسوم والأجور قبل إقفال الشهر"). Founder request:
"student tuition".

**Amended**: 2026-12-30 (with [037](../037-mobile-push-notifications/spec.md)). Recording a payment
(`kind = 'payment'`) sends an optional confirmation push under the guardian-only `tuition` category
to active verified guardian memberships of `payer_guardian_id` only (never amounts on lock screen,
never another payer). Opening the alert navigates to the guardian's `Statement`.

## Amendment for the redesigned desk (068, draft 2027-01-01)

[068](../068-tuition/spec.md) replaces the oldest-first desk suggestion in FR-007 with explicit
per-charge amounts. Its director queue handles over-limit requests. Its scheduled tuition reminders
are the sole exception to FR-014’s manual contact confirmation. Until rollout, the existing desk
continues to follow the 2026-12-29 decisions below.

## Clarifications

### Session 2026-11-30

- Q: What is the school's fee unit and instalment rule? → A: A monthly fee per child. (Founder decision 2026-11-30, question page.)
- Q: Which discounts, waivers and corrections does the director approve personally, and which are delegated to the finance officer? → A: The finance officer approves up to an amount; the director approves above it. The amount was not given, so it is a school setting the director sets. (Founder decision 2026-11-30, question page.)

### Session 2026-12-10

- Q: What does the first build of 006 cover? → A: Every user story, on the web and the JSON API.
  Receipt documents are deferred: FR-008, FR-009 and FR-011 (the numbered, school-branded receipt,
  its marked reprint, and printing or sharing it) wait for a later milestone, and so does the
  printed-receipt check of SC-002 and SC-005. Payments are still recorded, allocated, corrected and
  listed on statements; they carry no receipt number until receipts are built. The Android and iPhone
  finance screens are a later milestone too. (Founder decision 2026-12-10.)
- Q: When do the phone screens come? → A: Amended 2026-12-12 (founder decision, UX audit): the Android
  finance officer screens (follow-up list, payer account, desk payment, guardian statement) are built in
  [022](../022-phone-app-readiness/spec.md) FR-007, with the iPhone screens in the same feature.
  Receipts stay deferred.
- Q: US3 scenario 3 needs a closed period. → A: Periods are closed by feature 007. Until 007 is built
  no period is closed, so every correction follows scenarios 1 and 2. (Founder decision 2026-12-10.)
- Q: What does a guardian holding "can see charges" for a child see? → A: That child's charges,
  their adjustments and the amounts allocated to them, whoever the payer is. Never another child's
  charges, a payer's other payments or a payer's unapplied credit. (Planning decision 2026-12-10.)
- Q: May the administrator adjust charges? → A: Yes, with the `tuition` grant, up to the approval
  limit like the finance officer. Above the limit only the director approves. (Founder decision
  2026-12-10.)
- Q: A child has two current payers. Who is billed, and who may pay? → A: The charge is billed to one
  payer, the one listed first (lowest priority) on the period start. Any guardian who is a current
  payer of that child may pay it at the desk, and every current payer sees the child's charges. No
  charge is split. (Founder decision 2026-12-10.)
- Q: Who sets the approval limit? → A: The director or the finance officer. Adjustments above it
  still need the director. (Founder decision 2026-12-10.)

### Session 2026-12-29 (usability audit, issue 166)

- Q: How is a desk payment allocated? → A: The form fills the lines oldest due first and the officer
  confirms a remainder; the server never allocates silently (FR-007).
- Q: How far does overdue follow-up go? → A: A by-family view and a conversation opened with an
  editable draft, or a call. No bulk reminder.
- Q: What happens to an adjustment above the limit? → A: It stays director-only. The refusal names
  the limit and offers a message to the director with a draft.
- Q: What does a printed payer account carry in its footer? → A: Who printed it and when, without
  «وثيقة داخلية»: the family receives it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Set up what each family owes (Priority: P1)

The finance officer creates charges for a child: what it is for, the term or month, the amount in
the school's currency, the due date and the accountable payer (from the guardian links in feature
002). They can split a charge into instalments, apply an approved discount or waiver, and enter
opening balances carried over from before the platform. For a whole group or programme, they can
generate the term's charges from a fee schedule and review them before posting.

**Why this priority**: Nothing can be paid, receipted or followed up until charges exist.

**Independent Test**: Create a 12,000 DA charge with a 2,000 DA approved discount for one child and
generate a term's monthly charges for a group from a schedule; verify amounts, due dates and payers.

**Acceptance Scenarios**:

1. **Given** a 12,000 DA charge, **When** an approved 2,000 DA discount is applied, **Then** the
   amount due is 10,000 DA and the discount shows its approver and reason.
2. **Given** a fee schedule for a group, **When** finance generates charges, **Then** a preview lists
   each child, payer, amount and due date before anything is posted.
3. **Given** a child whose payer changes from next term (feature 002), **When** next term's charges
   are generated, **Then** they are assigned to the new payer and earlier charges stay with the
   former payer.

---

### User Story 2 - Record a payment at the desk and print a receipt (Priority: P1)

A parent pays cash at the desk for a sibling. The finance officer records the payment with date,
method (cash or transfer), reference and allocation to one or several of that payer's charges
(possibly across siblings). The system issues a uniquely numbered, school-branded Arabic receipt and
updates the payer's statement immediately.

**Why this priority**: This is the most frequent money action at the founding school and the
evidence families keep.

**Independent Test**: Record a 4,000 DA cash payment against the 10,000 DA charge above; print the
receipt; verify the receipt number, the school identity, the amount in the school's digit style and
the 6,000 DA outstanding balance.

**Deferred (2026-12-10)**: the receipt in this story (number, print, copy) waits for the receipts
milestone. Until then the payment is recorded and the statement updates; scenario 3 is deferred.

**Acceptance Scenarios**:

1. **Given** tuition of 12,000 DA, an approved discount of 2,000 DA and a payment of 4,000 DA,
   **When** the statement is viewed, **Then** 6,000 DA is outstanding and the receipt is for
   4,000 DA.
2. **Given** a payer with two children, **When** a single payment is allocated across both
   children's charges, **Then** the receipt set opens together with one numbered receipt per child.
3. **Given** a printed receipt, **When** it is reprinted later, **Then** it keeps the original
   receipt number and is marked as a copy.
4. **Given** money arrives before finance knows what it is for, **When** recorded, **Then** it is
   held as unapplied credit on the payer's account until allocated.
5. **Given** a pupil in البراعم 2 whose November 2026 tuition is paid on 3 December 2026,
   **When** finance prints the receipt for 8,500 DA, **Then** it shows
   «حقوق التمدرس لشهر نوفمبر 2026», the pupil and group, 8,500 DA in figures and words,
   and the December payment date on each copy in the shared A4 print layout.
6. **Given** 9,000 DA received with 5,000 DA allocated to one child and 3,500 DA to a sibling,
   **When** printed, **Then** each allocation identifies its own child, group and period,
   500 DA appears as unapplied credit and the total received is 9,000 DA.
7. **Given** a pupil has changed groups and the school has moved since issue, **When** an
   authorised user requests a copy, **Then** the original group and address remain on the copy.

---

### User Story 3 - Correct a payment without rewriting history (Priority: P1)

The finance officer discovers a payment was entered as 4,000 DA instead of 3,500 DA. They record a
reversal of the original and a replacement payment, with a reason. Both references remain visible to
finance; the family's statement shows the corrected balance. Refunds are recorded the same way.

**Why this priority**: Cash errors happen weekly; trust in balances depends on traceable corrections
(Constitution Principle V).

**Independent Test**: Correct the 4,000 DA payment to 3,500 DA; verify 6,500 DA is outstanding, both
receipt references are visible to finance, and the original receipt is marked reversed.

**Acceptance Scenarios**:

1. **Given** a 4,000 DA payment, **When** finance corrects it to 3,500 DA using a reversal and
   replacement, **Then** 6,500 DA is outstanding and both references remain visible to finance.
2. **Given** any reversal, **When** it is saved without a reason, **Then** the system refuses it.
3. **Given** a payment in a closed period, **When** finance tries to reverse it, **Then** a recorded
   approval is required (feature 007).

---

### User Story 4 - A payer sees their own statement and receipts (Priority: P2)

In the parent app, a guardian who is a designated payer opens a statement listing the charges
assigned to them, payments, receipts and remaining balance, and can view or download any receipt. A
guardian who is not the payer for a child sees no amounts for that child unless explicitly allowed.

**Why this priority**: Reduces desk visits and disputes; depends on Stories 1–3.

**Deferred (2026-12-10)**: viewing and downloading receipts, and the reversed-receipt mark of
scenario 2, wait for the receipts milestone. Until then the statement lists payments, and a reversed
payment is marked with a reference to its replacement.

**Independent Test**: Sign in as the payer and as the non-paying other parent; verify the first sees
the statement and receipts, and the second sees nothing financial unless granted.

**Acceptance Scenarios**:

1. **Given** siblings with different payers, **When** payer A opens their statement, **Then** they
   never see payer B's charges or transactions, including in search or notifications.
2. **Given** a reversed receipt, **When** the payer views it, **Then** it is clearly marked as
   reversed with a reference to its replacement.

---

### User Story 5 - Follow up dues and reconcile cash (Priority: P2)

Finance filters charges by status (due, overdue, paid), term and family, sees outstanding balances,
and reconciles cash and transfers separately for a date range (e.g. today's cash drawer). The
director sees authorised balance summaries on their home.

**Why this priority**: Month-end reconciliation depends on it, but day-one payments can be recorded
without it.

**Independent Test**: Record five cash and two transfer payments over two days; reconcile each method
per day; verify totals and the overdue list.

**Acceptance Scenarios**:

1. **Given** cash and transfer payments today, **When** finance opens the daily reconciliation,
   **Then** cash and transfers are totalled separately with the receipts behind each total.
2. **Given** charges past their due date and not fully paid, **When** finance filters overdue,
   **Then** exactly those charges appear with their payer.

---

### Edge Cases

- A payment exceeds the outstanding balance: the excess becomes unapplied credit, never a negative
  charge.
- A waiver is applied to a charge that was already partly paid: the paid part remains; the
  remaining balance is waived; refunds are a separate decision.
- A child withdraws mid-term: future charges are cancelled or kept according to an approved
  decision; past payments remain.
- A guardian is the payer for one child but not for the sibling: they see only their own charges.
- Two receipts are being printed at the same time at two desks: numbers stay unique and sequential
  per school.
- An opening balance is wrong after import: corrected with a linked adjustment and reason.
- A transfer is recorded but later bounces: reversed with reason; the receipt is marked reversed.

## Requirements *(mandatory)*

### Functional Requirements

**Charges**

- **FR-001**: A charge MUST have a student, a description, a term or period, an amount in the school
  currency, a due date and an accountable payer.
- **FR-002**: The founding school charges a monthly fee per child; charges are generated per child
  and per month. Finance MUST still be able to split a charge into instalments with their own
  amounts and due dates.
- **FR-003**: Finance MUST be able to generate a period's charges for a group or programme from a fee
  schedule with a preview before posting.
- **FR-004**: Discounts, waivers and corrections MUST record amount, reason and approver. The
  finance officer or the administrator (with the tuition grant) approves them up to an amount the
  director or the finance officer sets in school settings; above that amount only the director
  approves.
- **FR-005**: Finance MUST be able to enter opening balances per payer and student with a reference
  to their source.

**Payments and receipts**

- **FR-006**: Finance MUST be able to record a payment with date, method (cash or transfer),
  reference, payer and amount.
- **FR-007**: A payment MUST be allocated explicitly to one or more of the payer's charges, across
  siblings if needed; any unallocated amount MUST be held as unapplied credit. The payer's charges
  are those billed to them and those of any child for whom they are a current payer (a charge is
  billed to one payer; a second payer of the same child may pay it). The desk form MUST fill the
  allocation lines from the amount, oldest due first, as the amount is typed; the officer may change
  them. Saving a payment that leaves money as credit while an open charge of the payer could take it
  MUST ask for confirmation first.
- **FR-008** *(deferred 2026-12-10, planned in the receipts milestone 2026-12-15)*: Each payment MUST produce a receipt with a number that is unique and sequential within
  the school, the school's name, logo, contact details and configured legal identifiers, the
  payer, the allocations, and amounts in the school's digit style.
- **FR-009** *(deferred 2026-12-10, planned in the receipts milestone 2026-12-15)*: Receipts MUST be immutable; a reprint MUST keep the original number and be marked as a
  copy.
- **FR-010**: Corrections MUST be recorded as a linked reversal (and, if needed, a replacement
  payment or refund) with actor, date and reason; the original remains visible to finance.
- **FR-011** *(deferred 2026-12-10, planned in the receipts milestone 2026-12-15)*: Receipts MUST be printable on standard office printers and shareable as a document,
  with correct Arabic RTL layout.

#### Arabic receipt layout (FR-008, FR-009, FR-011)

Approved 2026-12-15 for the deferred receipts milestone. The [A5 print sample](receipt.pdf)
uses fictional data. The «نموذج تجريبي» mark belongs only to the sample.

![Arabic tuition receipt showing the school, pupil, group, tuition month and amount](receipt.png)

- **Header**. Place the school name on the right, the school logo (or the school-coloured Manbitna
  mark when no logo is uploaded) in the centre with the address directly below it, and «رقم الوصل»
  with the original number on the left. Omit «وصل استلام», legal identifiers, phone/email,
  association and branch fields so the header stays clean and fits one A5 landscape page. Leave
  out a missing address without inventing a substitute.
- **People**. Show «اسم التلميذ ولقبه» and «الفوج» together, followed by «استلمنا من» with
  the name of the payer who made the payment, even if another payer was billed.
- **Payment**. Keep «حقوق التمدرس لشهر {month} {year}» alongside «المبلغ المدفوع» and the currency on the same row. Use the charged month, never the payment date. For other charges and for unapplied credit («رصيد غير مخصّص»), show the label «البيان» beside the description and the amount paid. Show the amount in words without «فقط لا غير», paired on the same row with «طريقة الدفع». A partial payment shows only the amount received and makes no claim of full settlement.
- **Multiple allocations**. Issue one separately numbered receipt per student allocated in a
  payment (plus one for unapplied credit when a remainder is left), each using the exact
  single-student layout above with that student's name, applicable group, charge(s), subtotal
  and amount in words. Use the group for the billed period when identifiable; omit an unknown
  group rather than guessing. Unapplied credit gets its own receipt without assigning it a pupil
  or month. The receipts of a payment MUST sum to the single total received.
- **Footer**. Show «تاريخ الدفع» inline on a single line (with «المرجع» on its own inline row underneath when a reference is recorded, never appended to the payment method), beside compact space for «الإمضاء والختم», and keep «صدر عن منبتنا» at the end.
- **Print and copies**. Both the web receipt and the server-built PDF share the same receipt markup, typography and stylesheet. Each printed receipt sizes to its content with no fixed height or empty gap above the footer, stacked two-up on A4 portrait with a dashed cut line and «نسخة للمدرسة» on the school copy. Respect the school's digits, dates and currency. Keep names and numbers readable in RTL and all details clear in monochrome. Preserve the issued details on copies, with visible copy and reversal marks as applicable. Recheck access on every view, download and reprint. Permission to view a child's charges alone does not grant access to the payer's receipt.

**Statements and follow-up**

- **FR-012**: A payer MUST be able to see, in the app, their own charges, payments, receipts and
  remaining balance, and nothing else. A statement printed for a payer account MUST name the payer
  and their children and show the totals charged, paid, outstanding and credit. The receipts of one
  payment MUST open together.
- **FR-013**: Non-paying guardians MUST NOT see amounts unless granted the "can see charges" flag for
  that child (feature 002).
- **FR-014**: Finance MUST be able to filter charges by status (due, overdue, paid, waived), term,
  group and family. Payers MUST be findable by their name, a child's name or admission number and,
  for a holder of the contact permission, a phone number. Overdue charges MUST be viewable by family,
  with a way to contact the payer; nothing is sent without the officer confirming the text.
- **FR-015**: Finance MUST be able to reconcile cash and transfers separately for a date range, with
  the receipts behind each total. The page MUST show the received, refunded, reversed and net totals
  of the range and offer today and this month.
- **FR-016**: Tuition data MUST be accessible only to people holding the tuition permission
  (feature 001); teachers MUST never see family balances.
- **FR-017**: Tuition events MUST have no effect on teacher pay records (feature 007).
- **FR-018** *(added 2026-12-29)*: Submitting the same payment form or API request again MUST record
  one payment and one set of receipts. The same request with different content is refused.
- **FR-019** *(added 2026-12-29)*: A holder of the tuition permission MUST see on a student's record
  what is owed, with the ways to the payer account and to a new payment.

### Key Entities

- **Fee schedule**: a reusable definition of amounts and due dates for a programme, group or term.
- **Charge**: an amount owed for one student by one payer, with period, due date and status.
- **Instalment**: a scheduled portion of a charge with its own due date.
- **Discount / Waiver**: an approved reduction of a charge, with reason and approver.
- **Opening balance**: an amount carried over from before the platform.
- **Payment**: money received from a payer, with date, method and reference.
- **Allocation**: the part of a payment applied to a specific charge or instalment.
- **Unapplied credit**: received money not yet allocated.
- **Receipt**: the immutable, numbered document issued for a payment.
- **Reversal / Refund**: a linked record that cancels or returns a payment, with reason.
- **Statement**: the payer's view of their charges, payments and balance at a date.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Balances for a sample of ten families (or all, if fewer) reconcile exactly with the
  school's own records, including a discount, a partial payment and a reversal.
- **SC-002**: Finance records a desk payment and hands over a printed Arabic receipt in under 2
  minutes.
- **SC-003**: Zero cases in the agreed checks where a payer sees another payer's charges or
  transactions, including through search, receipts or notifications. A current payer of a child
  is not "another payer" for that child's charges (founder decision 2026-12-10).
- **SC-004**: 100% of receipts carry a unique number; no number is reused or skipped without a
  recorded reason.
- **SC-005**: Arabic-speaking school staff confirm the printed receipt's layout, digits and dates
  are correct on an actual printed copy. Check the single-month example and a multi-child
  payment in monochrome, including a second school with different branding and digit settings.

## Assumptions

- The pilot records cash and bank transfers made outside the platform; online payment is out of
  scope.
- The founding school's currency is Algerian dinars (DA, دج) without fractional units in practice;
  the system still supports minor units for other currencies.
- Legal identifiers on receipts (e.g. registration numbers) are free-text school settings; the
  school confirms which ones its receipts must carry.
- Period close and post-close approvals are specified in feature 007.
- Late fees and automatic penalties are out of scope for the pilot.
- Sibling discounts and a registration fee were not specified; if the school uses them, they are
  recorded as approved discounts and as a separate charge.

## Amendment (2026-12-23): server PDFs

Since [feature 045](../045-printable-documents/spec.md) receipts are printed from a PDF the server builds, not from
a web page. Where this spec describes a printable web page or HTML document, 045 applies.

## Amendment (2026-12-31): unified web and PDF receipt layout

The web receipt and the printed PDF now render the same markup, typography and stylesheet. Fixed
height on printed receipt halves was removed so the footer sits directly under the amount in words.
Non-monthly charges and unapplied credit («رصيد غير مخصّص») carry the «البيان» label beside the
amount paid, «فقط لا غير» is dropped from the amount in words, «طريقة الدفع» sits beside
«المبلغ بالحروف», «تاريخ الدفع» renders inline on one line, and any «المرجع» prints on its own
inline line beneath the date.
