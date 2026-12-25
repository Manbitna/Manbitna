# Research: Insurance status

## Where the status lives
**Decision**: keyed by `person_id`. **Why**: students and staff periods both point to a person, so a
teacher with two work periods, or also in the Employees list, has one status. **Rejected**: a column
on `students` and `staff` (two sources, no history).

## History
**Decision**: insert-only table, latest row wins; a row is written only when the value changes.
**Why**: constitution IV. **Rejected**: a flag plus audit events (audit is not the record).

## Permission
**Decision**: one `ManageInsurance` action for both seeing and marking. **Why**: the office roles
already hold `WriteStudents`, `ManageStaff` and People management, so per-kind checks add branches
and change nothing.

## Marking «select all»
**Decision**: the same body as printing (ids, or `all` with the list state), so the server resolves
ids through the list's own access-checked query. **Rejected**: sending every id from the client.

## Form of address
**Decision**: only the People list shows it as a column; replace it there. The field, its edit
control and the «not set» view stay, because message wording depends on it.
