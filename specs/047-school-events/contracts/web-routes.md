# 047 web routes

Office (`{role}` = director, administrator), under `/{role}/office/activities`:

| Method, path | Page |
|---|---|
| GET `` | List (046 data view): upcoming, drafts, past |
| GET `/new`, POST `` | Form; save draft or publish |
| GET `/{id}?tab=students\|supervisors\|conversation\|details` | Activity page |
| GET `/{id}/edit`, POST `/{id}` | Edit |
| GET/POST `/{id}/next` | Suggested next steps (dialog page) |
| GET/POST `/{id}/students/{student}/answer?view=&q=` | Record an answer; the list posts to it too («سجّل موافقة», «سجّل رفضًا»), and the redirect keeps the view and the search (FR-033) |
| POST `/{id}/invite` | Invite guardians not yet invited |
| POST `/{id}/ask` | Ask supervisors not yet asked |
| POST `/{id}/supervisors/{supervisor}/reply` | Record a supervisor's reply |
| POST `/{id}/discard` | Discard a draft |
| POST `/{id}/remind?view=&q=` | All unanswered, or `student=` |
| POST `/{id}/cancel` | Cancel with reason (a sheet on the activity page) |
| POST `/{id}/print` | PDF (045) from the list's own print: the view, search and selection choose who; `?phones=1` from the selection bar |

Supervisors, under `/{role}/activities/supervising/{id}` (teacher, staff roles, guardian): invitation, reply,
student list. Guardians answer on the child item's page reached from Home and the child's page.
Refusals: unknown, other school, not permitted and expired all return 404.
