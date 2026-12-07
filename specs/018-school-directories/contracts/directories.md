# Directory routes

- The existing office staff list path lists Teachers. The Administration employees list path
  lists Employees. Both use the same staff record identifiers and role checks.
- Staff list API takes optional `directory=teachers|employees`; omission returns the existing
  combined list. Both filters apply before pagination. Staff creation takes optional boolean
  `teaching` as described in [data-model.md](../data-model.md).
- POST to a directory's `/print` subpath with its current search and filters. The result is a
  school-scoped print document with at most 100 records. Any continuation POST preserves
  the filters and advances the cursor. Only authorised office roles can prepare these documents.
