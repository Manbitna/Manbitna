# Data model: Insurance status

## `insurance_marks` (insert-only)

| Column | Notes |
|---|---|
| `id` | uuid (the demo copy maps uuid ids) |
| `school_id` | tenant, RLS as other school tables |
| `person_id` | `(school_id, person_id)` references `persons` |
| `insured` | boolean |
| `set_by` | `(school_id, set_by)` references `memberships` |
| `set_at` | `clock_timestamp()`; the latest (`set_at`, `id`) wins |

Index `(school_id, person_id, set_at DESC, id DESC)`. Grant `SELECT, INSERT` to `manbitna_app`; no update or
delete. No new SQL function.

## Rules

- Status = latest mark; no mark means not insured.
- Eligible person: has a student record or a staff record. Others have no status, cannot be marked
  and match neither filter value.
- Setting writes one row per eligible person whose status differs, plus one `insurance.set` audit
  event each; the answer is the number changed.
- Two offices marking at once: both rows are kept, the later wins.
- Demo data: some insured and some not, among students, teachers and employees.
