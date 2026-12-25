# Contracts: Insurance status

All additions; released apps keep working.

## List state
Filter `insurance` = `insured` | `not-insured` on students, teachers, employees and People, kept in
the address like other filters (046 FR-020). Ignored for callers without `ManageInsurance`.

## List rows
JSON rows of the four lists gain `insured`: `true`, `false`, or absent (not eligible, or caller may
not see it).

## Marking
Web: `POST {list address}/insurance` — the list state, then repeated `id` (at most 1,000) or `all=1`,
plus `insured=true|false`. Redirects to the same list with the number changed.

API: `POST /m/{membershipId}/{list path}/insurance` with
`{view, q, sort, filters, ids, all, insured}`, answering `{changed}`. `403` without the action;
ids outside the list's reach change nothing.

Row menu and record page use the same operation with one id. Row ids are the list's own (student,
staff period, person); the server resolves them to persons.

## Columns
- People: `name, relation, email, insurance, access` (was `… email, address, access`).
- Students, teachers, employees: `insurance` added before status. Students' office print adds it too.

## MCP
The student, staff and people list tools gain the filter and field; one new tool marks.
