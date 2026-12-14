# Search inventory

Existing school searches reviewed for FR-001 and FR-006. Each uses the existing school-scoped endpoint or an already-loaded set of options; no search expands permissions.

| Surface | Search flows | Behavior |
| --- | --- | --- |
| Web | Rail and global people search | Global search endpoint, minimum already enforced by the endpoint; rail and results page refresh as typed. |
| Web | People, students, guardians, teachers, employees and group directories | Existing directory endpoints; form filters included in each request. |
| Web | Student enrolment and guardian attachment | Existing search fragments, initially empty; refresh as typed. |
| Web | Invite person, add staff person, add student to group | Existing page endpoints; only the choice list is replaced, preserving other fields. |
| Web | Tuition student and payer pickers, tuition follow-up, inventory filters | Existing page endpoints; results update without replacing the filter or action form. |
| Android | Global search, people, student, guardian and staff directories, enrolment and guardian candidates, group student picker, tuition follow-up, audit action | Existing APIs, with query changes launching searches. Searchable `MbSelect` options filter locally. |
| iPhone | Global search, people, student, guardian and staff directories, enrolment and guardian candidates, group student picker, tuition follow-up, audit action | Existing APIs, with query changes launching searches. Searchable `MbSelect` options filter locally. |

Server-side searches are debounced approximately 250–300 ms; clearing restores the existing empty or unfiltered state. Some existing endpoints accept one character, while global search enforces its existing minimum. Manual web submits remain available.
