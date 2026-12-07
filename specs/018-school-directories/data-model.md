# Data model

- `staff.teaching` is a boolean, default false for existing clients and rows. It is true when the
  office adds the stint from Teachers. It conveys no grant and does not change employment dates.
- The Teachers query matches this flag, any teaching assignment for the exact stint, or an active
  teacher membership of the person within the same school. Employees is its complement.
- Print views retain no document. The `directory.printed` audit event identifies the school,
  requester, directory and batch row count. The event tracks preparation, since the system dialog
  controls the actual printing.
