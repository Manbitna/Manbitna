# Data model: Spotlight (stage 1)

No table, column or migration.

In memory only, for one request:

- **Task**: key, target kind (none for a school task), permitted `domain::Action`, icon, destination.
- **Candidate**: record, task or page; title, detail, target; match tier and score.

## Stage 2

No table, column or migration. In memory, for one request:

- **Value**: date, amount (minor units) or recipient type, with the typed span it came from.
- **Part**: kind, label, problem, the query without it, replacement queries.
- **Candidate** gains the values its target carries (`date`, `student`, `mark`, `amount`, `groups`,
  `recipients`).

## 2026-12-23

No stored data. A result row also carries `membershipId`, `roleLabel` and `subject` for the length of
one answer.
