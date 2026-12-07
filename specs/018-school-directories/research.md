# Design decisions

- Keep one staff record per existing stint. An explicit teaching flag supports teachers before a
  teaching assignment or account exists. Existing teaching assignments and roles continue to
  qualify. Derive the complementary lists before the SQL limit.
- Print with ordinary HTML and the browser dialog, sharing existing permission checks and search.
  Use an explicit write request to audit each prepared batch and keep printing out of prefetch.
- Name links target existing authorised records. Task-specific controls stay beside the name.
