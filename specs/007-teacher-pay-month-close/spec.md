# Feature Specification: Teacher Pay and Month-End Close

**Feature Branch**: `007-teacher-pay-month-close`

**Created**: 2026-11-30

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "Teacher pay · أجور المعلّمين",
the teacher-pay rows of the illustrative DA table, "Month-end output" and step 4 of "The day the
pilot should handle", plus the Arabic director brief ("مراجعة الرسوم والأجور قبل إقفال الشهر",
"سجل واضح لما حدث وما تقرر"). Founder request: "teacher salaries".

## Clarifications

### Session 2026-11-30

- Q: How does the school pay teachers? → A: A combination of bases. Details were not given, so each teacher's combination is recorded as written in their staff agreement. (Founder decision 2026-11-30, question page.)
- Q: Which receipts, cash summaries and pay reports does the director use today to close the month? → A: Nothing formal yet; Manbitna proposes the month-end outputs. (Founder decision 2026-11-30, question page.)
- Q: Who approves corrections after a period is closed? → A: The director only. (Founder decision 2026-11-30, question page.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Record what each teacher is owed and paid (Priority: P1)

The finance officer records each teacher's agreed pay basis (as written in the staff agreement), and
for each period the approved amount due, any adjustments, payments made (date, method, reference)
and the outstanding amount. Amounts are entered and approved, not calculated automatically. A
teacher's pay never changes because of anything on the tuition side.

**Why this priority**: The founding school must pay teachers correctly from the first month; this is
the minimum viable pay record.

**Independent Test**: Record a 50,000 DA amount due for a month and a 30,000 DA payment; verify
20,000 DA outstanding and that only people with salary permission can see it.

**Acceptance Scenarios**:

1. **Given** teacher pay due of 50,000 DA with 30,000 DA already paid, **When** the pay record is
   viewed, **Then** 20,000 DA is outstanding.
2. **Given** the last family in a teacher's class misses an instalment, **When** the teacher's pay
   record is viewed, **Then** the agreed pay is unchanged.
3. **Given** a staff member without salary permission (including a director not granted it),
   **When** they open teacher pay, **Then** access is refused and no amount is shown anywhere.

---

### User Story 2 - Approve a cover allowance or other adjustment (Priority: P1)

After a substitute covers an extra session (feature 004), the director approves a 1,000 DA allowance.
The adjustment appears on the substitute's pay record, identifying the covered session and the
approver. Deductions or other adjustments (e.g. for unpaid leave) are likewise separate, approved
entries; a recorded absence or cover never changes pay on its own.

**Why this priority**: Cover is part of the pilot's operating day; the allowance closes the loop to
the teacher's pay.

**Independent Test**: From a published cover assignment, propose a 1,000 DA allowance, approve it as
director, and verify the substitute's outstanding amount increases from 20,000 to 21,000 DA with the
session and approver shown.

**Acceptance Scenarios**:

1. **Given** a substitute with 20,000 DA outstanding, **When** the director approves a 1,000 DA
   allowance for an additional cover session, **Then** 21,000 DA is outstanding and the entry
   identifies the session and approver.
2. **Given** a proposed adjustment not yet approved, **When** the pay record is viewed, **Then** it is
   shown as pending and does not change the outstanding amount.
3. **Given** a teacher absence recorded in feature 004, **When** the month's pay record is reviewed,
   **Then** the absence is shown as evidence but no deduction exists unless separately approved.

---

### User Story 3 - Review the month and produce month-end outputs (Priority: P2)

At month-end, finance reviews each teacher's sessions taught, cover given and absences as evidence,
confirms pay records, and produces for the same period: the fee ledger, the receipt list, outstanding
family balances (from feature 006) and a restricted teacher-pay summary. Each export is scoped to the
requester's permissions and recorded.

**Why this priority**: Month-end reconciliation is the founding director's main financial ritual; it
depends on Stories 1–2 and feature 006.

**Independent Test**: For one month with sample data, produce the four outputs; verify totals match
the underlying records and that the pay summary is unavailable to someone with tuition permission
only.

**Acceptance Scenarios**:

1. **Given** a month with payments and pay records, **When** finance produces month-end outputs,
   **Then** the fee ledger, receipt list, outstanding balances and pay summary all cover the same
   period and their totals match the records.
2. **Given** a user with tuition but not salary permission, **When** they export month-end outputs,
   **Then** the teacher-pay summary is not included.
3. **Given** any export, **When** it is produced, **Then** the export, its scope and its requester
   are recorded.

---

### User Story 4 - Close a period and control later corrections (Priority: P2)

After review, an authorised person closes the period for tuition and teacher pay. After closing, any
correction to a payment, charge, receipt or pay record in that period requires a recorded approval
and appears as a dated correction, not an edit.

**Why this priority**: Closing protects reconciled numbers; it matters from the first month-end.

**Independent Test**: Close October; attempt to reverse an October payment without approval
(refused); request and record approval; verify the correction is dated in November and references
the approval.

**Acceptance Scenarios**:

1. **Given** a closed period, **When** someone tries to change a record in it, **Then** the change is
   refused unless an approval is recorded.
2. **Given** an approved post-close correction, **When** month-end outputs for the closed period are
   reproduced, **Then** they show the original closed figures and the correction separately.

---

### Edge Cases

- A teacher leaves mid-month: their pay record for the partial period remains open until settled.
- An external substitute with no regular agreement covers a session: an allowance can still be
  approved and recorded against their staff record.
- A pay payment is split across two dates or methods: each payment is recorded with its own
  reference.
- An approval is withdrawn before payment: the pending adjustment is cancelled with a reason.
- An overpayment to a teacher: recorded as a negative outstanding (amount owed back) with a note,
  never hidden.
- The director is also the finance officer at a small school: the system records the same person as
  proposer and approver but flags it in the audit trail.

## Requirements *(mandatory)*

### Functional Requirements

**Pay records**

- **FR-001**: Finance MUST be able to record, per staff member, the agreed pay basis as described in
  their staff agreement (e.g. monthly amount, hourly rate, per-session rate) with effective dates.
  The founding school uses a combination of bases, recorded for each teacher as written in their
  agreement; nothing is computed automatically in the pilot (FR-003).
- **FR-002**: For each staff member and period, finance MUST be able to record the approved amount
  due, adjustments, payments (date, method, reference) and see the outstanding amount.
- **FR-003**: Pay amounts MUST be entered and approved; the system MUST NOT compute pay automatically
  in the pilot.
- **FR-004**: Teacher pay MUST be independent of tuition billed, collected, waived or overdue; no
  tuition event may change a pay record.
- **FR-005**: Pay data MUST be visible only to people holding the salary permission (feature 001),
  including the director only if explicitly granted.

**Adjustments**

- **FR-006**: An adjustment (allowance or deduction) MUST have an amount, reason, proposer, approver,
  approval date and, for cover allowances, the covered session.
- **FR-007**: Pending adjustments MUST NOT change the outstanding amount until approved.
- **FR-008**: Absences and cover from feature 004 MUST be viewable on the pay record as evidence and
  MUST NOT create adjustments automatically.

**Month-end**

- **FR-009**: Finance MUST be able to produce, for the same period, the fee ledger, receipt list,
  outstanding family balances and a restricted teacher-pay summary. The school has no formal
  month-end reports today, so these four outputs become its standard month-end pack; the director
  reviews them at the first pilot month-end.
- **FR-010**: Exports MUST be scoped to the requester's permissions and recorded with requester,
  scope and time.
- **FR-011**: An authorised person MUST be able to close a period for tuition and teacher pay.
- **FR-012**: After a period is closed, any correction affecting it MUST be approved by the director
  and recorded as a dated correction referencing that approval.
- **FR-013**: Closed-period outputs MUST be reproducible as closed, with later corrections shown
  separately.

### Key Entities

- **Pay agreement**: a staff member's effective-dated pay basis as agreed with the school.
- **Pay record**: one staff member's pay for one period: amount due, adjustments, payments,
  outstanding, status.
- **Adjustment**: an allowance or deduction with reason, proposer, approver and optional linked
  session.
- **Pay payment**: money paid to a staff member, with date, method and reference.
- **Accounting period**: a month (or school-chosen period) that can be open or closed.
- **Approval**: a recorded decision by an authorised person, referenced by adjustments and post-close
  corrections.
- **Month-end export**: a produced output with its period, scope, requester and time.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Pay records for a sample of five staff (or all, if fewer) reconcile exactly with the
  school's own records, including a cover allowance.
- **SC-002**: Finance produces all four month-end outputs for a month in under 10 minutes.
- **SC-003**: Zero unauthorised pay disclosures in the agreed checks, including exports, search and
  the director's home without a salary grant.
- **SC-004**: 100% of post-close corrections reference a recorded approval.
- **SC-005**: The director confirms month-end outputs replace their current manual month-end
  summary.

## Assumptions

- The pilot records pay made outside the platform (cash or transfer); bank payouts are out of scope.
- Statutory payroll (social-security contributions, income-tax withholding, payslips with legal
  mentions) is out of scope until a separate spec adds it.
- Teachers viewing their own pay records in the app is out of scope for the pilot.
- The default period is a calendar month.
- Tuition-side records and reconciliation are specified in feature 006.
