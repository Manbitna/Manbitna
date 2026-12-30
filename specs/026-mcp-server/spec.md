# Feature Specification: Manbitna MCP Server (Director Role)

**Feature Branch**: `dogganidhal-manbitna-mcp-server`

**Created**: 2026-12-14

**Status**: Draft

> **Replaced by [053](../053-operator-access/spec.md) (2026-12-26)**: the assistant no longer approves or revokes operator support grants (FR-014); those tools are removed.

**Input**: User description: "create an MCP server for Manbitna, the goal is for the MCP server to have as much parity as possible with the real web app, let's concentrate on the director role first"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Connect as a School Director and Review Today's School State (Priority: P1)

A school director connects their AI assistant to Manbitna using their director membership in a single school. They ask the assistant for an overview of the school today—unresolved absences, uncovered sessions, outstanding attendance registers, tuition follow-up totals, unread inbox items—and search across students, guardians, staff, groups, rooms, and equipment using Arabic (with or without diacritics and letter variants), French, or English.

**Why this priority**: Authentication, strict single-school tenant scoping, director role enforcement, home overview, and Arabic-tolerant search form the foundation for every other capability. Without a safe, verified director connection and read-only school visibility, no operational workflow can run.

**Independent Test**: Connect an assistant as the director of School A, request the active school context, director home summary, and several Arabic-tolerant searches; verify all returned figures and records match the web app for School A, and verify that School B's records are completely unreachable and non-director memberships are refused.

**Acceptance Scenarios**:

1. **Given** an authenticated director of School A, **When** their assistant requests the active context and director home summary, **Then** the server returns School A's identity, the director's active role and granted permissions, and the same live summary figures shown on the web director home.
2. **Given** an authenticated director of School A, **When** their assistant searches with Arabic text lacking diacritics or using variant letters (such as ا/أ/إ, ه/ة, ي/ى), **Then** the server returns matching students, guardians, staff, groups, rooms, and inventory items from School A only.
3. **Given** a person who holds a non-director role (such as teacher, guardian, student, administrator, or finance officer) or a director whose membership has been ended or suspended, **When** they attempt to use a director MCP capability, **Then** the server refuses the request without disclosing school records.
4. **Given** a director of School A who passes a record identifier belonging to School B, **When** their assistant attempts to read or modify that record, **Then** the server refuses the request and does not reveal whether the record exists in School B.

---

### User Story 2 - Manage Students, Guardians, and Family Links (Priority: P2)

A director uses their assistant to look up student records, enrol a new student, update student details, transition a student's enrolment lifecycle (withdraw, transfer, graduate, archive, re-enrol), create or update guardians, link or unlink guardians with effective dates and payer/primary/emergency designations, verify guardian links, review and resolve duplicate student records, issue or revoke student attendance QR cards, and run bulk spreadsheet imports.

**Why this priority**: Student and family records are the core registry of the school; directors frequently answer parent calls, enrol pupils, and fix family links during the school day.

**Independent Test**: Using only the MCP server as a director, enrol a fictional student, create a guardian, link them as primary guardian and payer, verify the link, issue a QR attendance card, inspect the student record, and confirm every change appears identically on the web app and in the audit trail.

**Acceptance Scenarios**:

1. **Given** an authenticated director, **When** their assistant enrols a new student and links a guardian with effective date and roles, **Then** both records and their verified relationship are persisted and immediately visible on the web directory and student profile.
2. **Given** a director whose `contact_visibility` permission has been revoked, **When** their assistant reads a student or guardian record, **Then** guardian phone numbers and staff personal contact numbers are withheld while non-contact fields remain readable.
3. **Given** an authenticated director, **When** their assistant transitions a student's status or revokes a QR card, **Then** historical records remain intact and the change is recorded with actor, timestamp, and reason.
4. **Given** an authenticated director with candidate duplicate students or import rows, **When** their assistant inspects duplicates or validates and applies an import, **Then** the server enforces the same validation rules and duplicate checks as the web app.

---

### User Story 3 - Manage Staff, Groups, Rooms, Academic Calendar, and Timetables (Priority: P2)

A director uses their assistant to browse and manage teachers and employees, manage programmes, levels, groups, and effective-dated student group enrolments, manage rooms and campuses, configure the academic calendar (terms, holidays, non-teaching days), inspect any group's, teacher's, student's, or room's weekly timetable, edit and publish draft timetables with effective dates, and record daily schedule changes (cancellations, reschedules, room swaps).

**Why this priority**: Daily school operations depend on accurate groups, staff assignments, rooms, and timetables. Directors regularly inspect who is teaching where and adjust schedules when plans change.

**Independent Test**: As a director via MCP, create a group, enrol a student effective from a chosen date, create and publish a draft timetable slot, inspect the group's and teacher's weekly timetable, and record a one-off room change; verify parity with the web timetable and today views.

**Acceptance Scenarios**:

1. **Given** an authenticated director, **When** their assistant requests the weekly timetable for a group, teacher, student, or room, **Then** the server returns the same seven-day schedule, rest days, and effective schedule changes shown on the web app.
2. **Given** an authenticated director, **When** their assistant creates or edits a draft timetable and publishes it with an effective date, **Then** past weeks remain unchanged and the new timetable takes effect from the specified date.
3. **Given** an authenticated director, **When** their assistant records a daily schedule change (such as a room change or session cancellation), **Then** today's sessions view reflects the change immediately without rewriting past taught sessions.

---

### User Story 4 - Oversee Teacher Absences, Cover Desk, and Student Attendance (Priority: P2)

A director uses their assistant to report, confirm, amend, or cancel teacher absences, view uncovered sessions, rank eligible cover teachers, assign or remove cover (including inviting an external substitute), monitor outstanding and submitted attendance registers, inspect register entries, record audited post-submission attendance corrections with a mandatory reason, manage the family attendance release queue, log absent-pupil family contact attempts, and update attendance settings.

**Why this priority**: Morning absence, cover assignment, and attendance follow-up are the most time-sensitive daily director workflows.

**Independent Test**: As a director via MCP, report a teacher absence, query eligible cover teachers, assign cover, inspect a submitted student attendance register, record a post-submission correction with a reason, and verify that the original submission is preserved alongside the linked correction and audit entry.

**Acceptance Scenarios**:

1. **Given** a reported teacher absence affecting today's sessions, **When** the director's assistant queries uncovered sessions and eligible cover candidates, **Then** the server returns the same eligibility ranking as the web cover desk and lets the director assign cover.
2. **Given** a submitted attendance register, **When** the director's assistant submits a correction with a reason, **Then** the original register entry is never overwritten; a new linked correction record is created with actor, timestamp, and reason.
3. **Given** a submitted attendance register, **When** the director's assistant attempts a correction without providing a reason, **Then** the server rejects the request with a clear validation error.
4. **Given** absent pupils awaiting family follow-up or attendance release, **When** the director's assistant logs a family contact attempt or releases attendance to families, **Then** the state matches the web attendance desk.

---

### User Story 5 - Communicate via the School Inbox and Notices (Priority: P3)

A director uses their assistant to read inbox notices and private reply threads, check notice acknowledgement and delivery follow-up status, preview an audience, compose and send notices to the whole school, a group, a role, or selected recipients (with optional acknowledgement requirement or private replies), reply to or archive threads, and manage inbox settings.

**Why this priority**: Clear, audited school-wide and targeted communication is central to running the school; AI assistance is especially helpful for drafting Arabic notices and checking who has not yet acknowledged an urgent message.

**Independent Test**: As a director via MCP, send a notice requiring acknowledgement to a group, inspect its follow-up acknowledgement list, reply to a private thread, and confirm that in a demo school all outgoing alerts land only in the demo mailbox and never reach external delivery services.

**Acceptance Scenarios**:

1. **Given** an authenticated director, **When** their assistant sends a notice to a selected audience, **Then** the notice is delivered to the same verified recipients as the web app, never exposing guardian phone numbers to other families.
2. **Given** a sent notice requiring acknowledgement, **When** the director's assistant queries follow-up status, **Then** the server returns who has acknowledged and who has not.
3. **Given** a director operating in a demo school copy, **When** their assistant sends a notice or invitation, **Then** outbound alerts are captured in the demo mailbox and no external email or push sender is invoked.

---

### User Story 6 - Manage Family Tuition, Payments, and Reconciliation (Priority: P3)

A director with the `tuition` permission uses their assistant to manage fee schedules, generate monthly charges, create single charges or opening balances, apply discounts, waivers, or corrections (with mandatory reasons and approval-limit enforcement), inspect overdue payers and guardian statements, record desk payments with explicit charge allocations or unapplied credit, allocate unapplied credit, record linked payment reversals or refunds, view cash and transfer reconciliation summaries, and update tuition settings.

**Why this priority**: Tuition follow-up and month-end reconciliation are high-frequency director tasks, and strict ledger integrity is a constitutional non-negotiable.

**Independent Test**: As a director with `tuition` permission via MCP, create a fee schedule, generate a charge, record a desk payment allocated to that charge, view the payer's statement and reconciliation totals, then revoke `tuition` permission and verify every tuition capability is immediately refused.

**Acceptance Scenarios**:

1. **Given** an authenticated director with `tuition` permission, **When** their assistant records a desk payment with explicit charge allocations, **Then** integer minor-unit amounts are posted to the ledger, balances update accurately, and any unallocated remainder is recorded as unapplied credit.
2. **Given** an authenticated director with `tuition` permission, **When** their assistant reverses or refunds a payment or adjusts a charge, **Then** the original ledger entry is preserved immutably and a linked reversal/adjustment entry is created with actor, timestamp, and reason.
3. **Given** a director whose `tuition` permission has been revoked, **When** their assistant invokes any tuition read or write capability, **Then** the server immediately refuses the request.

---

### User Story 7 - Manage School Inventory, Administration, Settings, and Audit Trail (Priority: P3)

A director uses their assistant to manage numbered school equipment (list, filter, inspect history, add single or batch items, move between rooms, update condition, retire, restore) and to perform school administration: list school people and memberships, invite new staff/guardians/students, resend or revoke invitations, change roles, grant or revoke permissions (including `manage_roles`, `tuition`, `contact_visibility`, `salary_visibility`) and delegated grants, end/suspend/restore memberships, update school settings and curated branding (palette and style), approve or revoke time-limited operator support grants with a recorded purpose, and query the school audit trail.

**Why this priority**: Completes full director web-app parity so a director can administer people, permissions, school settings, equipment, and governance audits from the same assistant.

**Independent Test**: As a director via MCP, add a batch of inventory items, move one to a room and retire it; invite a new staff member, grant and then revoke a permission, update a school setting, and inspect the audit trail confirming every administrative action is logged with who, what, when, and why.

**Acceptance Scenarios**:

1. **Given** an authenticated director with `manage_roles`, **When** their assistant invites a person, changes a role, or grants/revokes a permission, **Then** the change takes effect immediately on subsequent reads and writes and is written to the audit trail.
2. **Given** an authenticated director, **When** their assistant updates school branding, **Then** only curated Manbitna palettes and styles are accepted; arbitrary colours or fonts are rejected.
3. **Given** an authenticated director, **When** their assistant queries the audit trail, **Then** only School A's audit entries are returned, showing actor, action, timestamp, target, and recorded reason.
4. **Given** an authenticated director, **When** their assistant adds, moves, retires, or restores numbered inventory items, **Then** each item retains its full movement and condition history.

---

### Edge Cases

- **Revoked membership or permission mid-session**: If a director's membership is ended, suspended, or a sensitive permission (`tuition`, `contact_visibility`, `manage_roles`) is revoked after the MCP connection is established, the very next tool call MUST reflect the revocation immediately because access is re-checked at read/write time.
- **Multi-school or multi-role person**: If a person holds memberships in two schools, or both a Director and Guardian membership in the same school, each MCP session/request MUST bind explicitly to one director membership in one school and never blend data across memberships or schools.
- **Non-existent vs cross-tenant identifiers**: Requesting a record ID from another school MUST behave identically to requesting an unknown ID (never leaking existence across tenants).
- **Arabic text, digits, and currency formatting**: All amounts MUST be represented as exact integers in the school's currency minor unit (never floating point), accompanied by the school's currency code and minor-unit scale so clients cannot misinterpret values across schools with different currencies. Names and Arabic text MUST be preserved exactly as entered.
- **Immutable history enforcement**: Any attempt to overwrite or delete historical records (submitted registers, sent notices, ledger payments/charges, audit entries) MUST be refused; only linked corrections/reversals with a reason are permitted.
- **Invalid or missing required reasons**: Corrections to submitted attendance, financial adjustments/reversals, support grant approvals, and other audited actions MUST reject empty or missing reasons.
- **Demo school isolation**: Connecting the MCP server to a demo school copy MUST keep all mutations inside that visitor's isolated demo copy and route all outbound communications exclusively to the demo mailbox.
- **Large lists and pagination**: Directories, charge lists, inbox histories, and audit logs MUST support bounded pagination and filtering so responses stay fast and within platform request limits.
- **Features not yet live on the web app**: Teacher pay (feature 007) and numbered printed receipts (deferred in feature 006) are not yet live on the web app; the MCP server MUST NOT fabricate or stub partial write behaviour for unbuilt features, and MUST clearly report when an area is not yet available.

## Requirements *(mandatory)*

### Functional Requirements

#### Connection, Authentication, and Scoping

- **FR-001**: The system MUST expose a remote hosted MCP server reachable directly from MCP-compatible AI clients without requiring a local companion install on the director's device.
- **FR-002**: The system MUST authenticate MCP clients using revocable, expiring personal access tokens that a director creates and manages from their Manbitna account. Each token MUST be bound to a single director membership in a single school, revealed only once upon creation, never stored in plain form, and revocable at any time with immediate effect. Creating and revoking a token MUST be recorded in the audit trail.
- **FR-003**: Every MCP request MUST execute under an explicitly selected single director membership in a single school; cross-school access MUST be impossible, and non-director memberships MUST be refused in this initial release.
- **FR-004**: The system MUST re-verify membership status, role, and sensitive permissions (`manage_roles`, `tuition`, `contact_visibility`, `salary_visibility`) on every single MCP call rather than caching grants for the life of a connection.
- **FR-005**: Every MCP action MUST enforce the exact same domain rules, tenant isolation, permission boundaries, and immutable-history invariants as the Manbitna web app.

#### Director Web-App Parity Capabilities

- **FR-006**: **Context, Home & Search**: The MCP server MUST allow a director to inspect their active school and membership context (including school configuration such as timezone, currency, weekend days, language/digit preferences, and active permissions), retrieve the live director home summary, and run Arabic-tolerant global search across school entities.
- **FR-007**: **Students & Families**: The MCP server MUST provide full director parity for listing, searching, viewing, enrolling, updating, and transitioning the lifecycle of students; listing, creating, updating, linking, unlinking, and desk-verifying guardians; reviewing and resolving duplicate students; issuing, revoking, and inspecting student attendance QR cards; and validating/applying bulk student-family imports. Guardian and staff personal contact details MUST be withheld when `contact_visibility` is absent.
- **FR-008**: **Staff, Groups, Rooms & Calendar**: The MCP server MUST provide full director parity for listing, viewing, creating, updating, and archiving teachers and employees (including teaching/cover qualifications); managing programmes, levels, groups, teacher assignments, and effective-dated student enrolments; managing rooms and campuses; and managing academic calendar terms, holidays, and non-teaching/special days.
- **FR-009**: **Timetables & Daily Schedule**: The MCP server MUST provide full director parity for viewing published and draft weekly timetables (for the school, any group, teacher, student, or room), creating and editing draft timetable slots, publishing timetables with effective dates, viewing today's sessions, and recording daily schedule changes.
- **FR-010**: **Absences, Cover & Attendance**: The MCP server MUST provide full director parity for reporting, confirming, amending, and cancelling teacher absences; viewing uncovered sessions, ranking eligible cover teachers, assigning/changing/removing cover, and inviting external substitutes; listing and inspecting outstanding and submitted attendance registers; recording linked post-submission attendance corrections with a mandatory reason; managing family attendance release and absent-pupil contact attempts; listing, recording, changing and cancelling absences announced by families, without their reason (059 FR-016); and reading/updating attendance settings.
- **FR-011**: **School Inbox & Notices**: The MCP server MUST provide full director parity for listing and reading notices and private reply threads, previewing audiences, composing and sending notices (with optional acknowledgement and private-reply settings), inspecting acknowledgement/delivery follow-up, replying to and archiving threads, and managing inbox settings.
- **FR-012**: **Family Tuition & Reconciliation**: When the director holds the `tuition` permission, the MCP server MUST provide full director parity for managing fee schedules and generating monthly charges; creating single charges and opening balances; applying discounts, waivers, and audited charge corrections within approval rules; listing overdue payers and viewing guardian statements; recording desk payments with explicit allocations or unapplied credit; allocating unapplied credit; recording linked reversals and refunds with mandatory reasons; viewing cash/transfer reconciliation summaries; and updating tuition settings. All money inputs and outputs MUST use exact integer minor units with explicit currency metadata.
- **FR-013**: **School Inventory**: The MCP server MUST provide full director parity for listing, filtering, and inspecting numbered equipment items and their history; adding single or batch items; moving items between rooms and updating condition; and retiring and restoring items.
- **FR-014**: **School Administration, Settings & Audit**: When the director holds `manage_roles` (or `manage_settings` for settings), the MCP server MUST provide full director parity for listing people and memberships; inviting people, resending, and revoking invitations; changing roles, granting/revoking permissions and delegated grants, and ending/suspending/restoring memberships; reading and updating school settings, curated branding (palette and style), and campuses; approving and revoking time-limited operator support grants with a recorded purpose; and querying the school audit trail.

#### Auditability, Localisation, Safety, and Demo Compliance

- **FR-015**: Every state-changing MCP action MUST record the acting director, timestamp, and reason (where applicable) in the school's existing audit trail, and MUST preserve history rather than rewriting past records.
- **FR-016**: All MCP tool descriptions, error messages, and structured validation errors MUST be clear, deterministic, and carry stable machine-readable error codes alongside localized human-readable messages (supporting Arabic as the primary language, plus French and English according to the actor's or request's language preference).
- **FR-017**: Read-only tools MUST be clearly distinguished from state-changing and destructive/high-impact tools (via standard MCP tool annotations such as read-only and destructive hints) so AI clients can prompt directors for confirmation before consequential actions.
- **FR-018**: When connected to a demo school copy, all MCP actions MUST remain isolated to that demo copy and route all outbound messages (invitations, inbox alerts) exclusively to the demo mailbox.
- **FR-019**: Any web-app director capability that cannot be exposed meaningfully over MCP (for example, browser-rendered print views or binary photo upload/download if deferred) MUST be explicitly documented as an exclusion with its rationale rather than silently omitted.

### Key Entities *(include if feature involves data)*

- **MCP Connection / Client Session**: Represents an authenticated AI client session bound to a single director membership in a single school, subject to revocation and live permission re-checks.
- **MCP Tool Surface**: The structured set of director read and write capabilities grouped by school operational domain (context/search, students/families, staff/groups/calendar, timetables/daily schedule, absences/cover/attendance, inbox/notices, tuition/finance, inventory, administration/audit), each carrying explicit input validation, output schema, and safety annotations.
- **MCP Resources (optional read views)**: Read-only addressable summaries (such as the active school configuration, director home snapshot, or today's schedule) that AI clients can attach as context without invoking mutating actions.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: **Director web-app parity**: 100% of live, non-print director workflows currently available in the Manbitna web app (across features 001–006, 012–013, 018–021, 025) are completable through the MCP server, with any print/binary-media exclusions explicitly documented.
- **SC-002**: **Zero cross-tenant or privilege leaks**: 100% of automated negative security tests pass—covering cross-school access (School A director attempting to read/write School B), non-director roles attempting director tools, revoked memberships, and revoked sensitive permissions (`tuition`, `contact_visibility`, `manage_roles`).
- **SC-003**: **Multi-school configuration parity**: Every MCP capability passes automated verification against at least two fixture schools with different currencies, weekend days, attendance modes, and branding, with zero hard-coded pilot assumptions.
- **SC-004**: **End-to-end director task completion**: A director using a standard MCP-compatible AI client can complete common daily operations—checking today's absences and assigning cover, enrolling a student with a guardian, recording an allocated tuition payment, and sending a group notice—in under 2 minutes per task, with results immediately matching the web app.
- **SC-005**: **History and audit integrity**: 100% of audited director mutations performed through MCP (attendance corrections, financial adjustments/reversals, role/permission changes, lifecycle transitions) preserve prior records immutably and produce matching audit trail entries visible on the web app.
- **SC-006**: **Demo safety**: 100% of outbound notifications and invitations triggered through MCP against a demo school are captured in the demo mailbox with zero external deliveries.

## Assumptions

- **Role scope for v1**: This specification covers the **Director** role only. Other roles (Administrator, Finance Officer, Teacher, Guardian, Student) will be added in follow-up specs once the director surface is proven, reusing the same authorization and tenant-isolation foundation.
- **Built web-app parity boundary**: Parity targets features currently live on the web app. Features not yet built (such as Feature 007 Teacher Pay and deferred numbered receipts in Feature 006) are out of scope until those features exist on the web app, at which point their MCP capabilities will be added alongside them.
- **Print and binary media exclusions**: Browser-rendered print layouts (printable office directories, printable QR student card sheets, browser-printed receipts) and raw image/logo binary uploads are out of scope for v1; the MCP server exposes the underlying structured data (directory records, QR card issuance/status, statement data) instead.
- **Safety confirmations**: High-impact mutations (sending notices to families, financial reversals/adjustments, permission changes, archiving/lifecycle transitions) rely on standard MCP tool safety annotations so the AI client can prompt the director for confirmation, combined with Manbitna's mandatory audit reasons and preview/read tools (such as audience preview) before executing writes.
- **Existing business logic as single source of truth**: The MCP server delegates to Manbitna's existing domain rules and data access rather than duplicating validation, permission checks, or ledger calculations.
- **Second-school readiness**: All dates, weekend days, attendance modes, currencies, and labels come from the active school's configuration, never hard-coded for Algeria or Algerian dinars.
