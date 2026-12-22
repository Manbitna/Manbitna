# Data model: Spotlight (stage 1)

No table, column or migration.

In memory only, for one request:

- **Task**: key, target kind (none for a school task), permitted `domain::Action`, icon, destination.
- **Candidate**: record, task or page; title, detail, target; match tier and score.
