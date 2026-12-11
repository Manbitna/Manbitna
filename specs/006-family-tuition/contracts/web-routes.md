# Contract: tuition web routes

Server-rendered (Askama + htmx), `Cache-Control: no-store`, Arabic RTL first. The finance routes live
under the existing area path `/s/{slug}/{role}/finance/tuition` (001 T077). `{role}` is `director`,
`administrator` or `finance_officer`. Access actions are in [research R8](../research.md#r8-access).
A missing grant answers the existing 403 page. An id outside the school, or not readable, answers
404.

## Finance desk (ViewTuition to read, RecordTuition to write)

| Method | Route | Page or effect | FR |
|---|---|---|---|
| GET | `…/finance/tuition` | **Follow-up**: three figures (outstanding, overdue, collected this month), then the charges table. Filters: `status` (default `overdue`), `month`, `group`, `programme`, `q` (payer or student name, Arabic-tolerant; the spec's "family" filter is the payer), `by=student`. 50 rows a page | FR-014, US5 |
| GET | `…/finance/tuition/payers/{guardianId}` | Payer account: children, charges with status, payments (reversed ones marked and linked to their replacement), unapplied credit, and the actions below | FR-007, FR-010, FR-012 |
| GET, POST | `…/finance/tuition/payers/{guardianId}/payments/new` | Record a payment: date, method, reference, amount, then one allocation line per open charge this guardian may pay (billed to them, or of a child they are a current payer of), across siblings. `GET ?amount=` (the "spread" button) pre-fills the lines oldest due first; `?replaces={paymentId}` pre-fills from a reversed payment. Any remainder becomes credit | FR-006, FR-007 |
| POST | `…/finance/tuition/payers/{guardianId}/allocations` | Allocate credit to open charges | FR-007 |
| GET, POST | `…/finance/tuition/payments/{id}/reverse` | Reason (required). `then=replace` goes on to the payment form with `?replaces={id}`, filled from the original on the server | FR-010, US3 |
| GET, POST | `…/finance/tuition/payers/{guardianId}/refunds/new` | Refund from credit, with a reason | FR-010 |
| GET, POST | `…/finance/tuition/charges/new` | One charge or opening balance: student, payer (the student's payer links), kind, description, month, amount, due date, optional instalments. Opening balance needs its source reference | FR-001, FR-002, FR-005 |
| GET | `…/finance/tuition/charges/{id}` | Charge detail: instalments, adjustments with approver and reason, allocations | FR-004 |
| POST | `…/finance/tuition/charges/{id}/adjustments` | Discount, waiver, cancellation or correction with reason (AdjustCharges: director, finance officer or administrator with `tuition`). Above the limit only for the director (the form says so) | FR-004 |
| GET, POST | `…/finance/tuition/schedules` | List, add and archive fee schedules | FR-003 |
| GET | `…/finance/tuition/generate?schedule=&month=` | Preview: student, payer, amount, due date, and a "no payer" or "already charged" mark | FR-003 |
| POST | `…/finance/tuition/generate` | Post the preview (`schedule`, `month`, `hash`). A changed preview answers the preview again with a notice | FR-003 |
| GET | `…/finance/tuition/reconciliation?from=&to=` | Cash and transfer totals for the range (default today), each with its payments. Reversals count negative on their own date | FR-015 |

Every form validates on the server and re-renders with field errors (002 pattern). Amounts are
entered in the school's major unit and parsed to minor units ([R11](../research.md#r11-money-in-rust-and-on-screen)).
The header band holds the add actions: "تسجيل دفعة", "رسوم جديدة", "توليد الرسوم".

## Settings (director or finance officer)

| Method | Route | Effect |
|---|---|---|
| GET, POST | `/s/{slug}/{role}/admin/settings/tuition` (director or finance officer) | The approval limit (FR-004). A new tab in the existing school administration tabs (`…/admin/settings`) |

## Homes

The director and finance officer web home shows one tuition block to whoever may `ViewTuition`:
outstanding, overdue and collected this month, a link to the follow-up list, the overdue count
linking to the list filtered on `overdue`, and the last five payments. The home section ids of the
API are unchanged (`receipts` stays: the Android and iPhone apps and 001's contract name it); recent
payments are web only until those clients are built.

## Guardian (ViewChildCharges)

| Method | Route | Page |
|---|---|---|
| GET | `/s/{slug}/guardian/child/{id}` | Existing child page. The statement section lists the child's charges, status, adjustments and amounts paid |
| GET | `/s/{slug}/guardian/statement` | The payer's account across their children: charges, payments (reversals marked), credit, balance. 404 when the guardian pays nothing: no payer link, no charge billed to them, no payment |

The guardian home gets a statement action when the guardian is a current payer of a child, or has a
charge billed to them or a payment received. It is a home action and not a navigation item:
navigation entries are decided per role and grant, and paying is a fact of each guardian link. A
guardian who may only see charges reads them on the child's page.
