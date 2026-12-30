# Web routes contract: 002 Student and family records

Server-rendered pages served by the Rust Worker (Askama + htmx). This is the web counterpart of
[openapi.yaml](openapi.yaml): URLs, what each page shows, who may open it, and the conventions
specific to this feature. Everything in 001's [web-routes.md](../../001-school-workspace-access/contracts/web-routes.md)
"Conventions (all pages)" applies unchanged (RTL document, header with school and role, `/s/{slug}/{role}/…`
context, Origin check, CSP, forms that work without JavaScript, `HX-Request` fragments, Arabic error
pages, 30 KB JS budget).

Components are cited from [009 components.md](../../009-design-system/contracts/components.md) by number.

## Conventions specific to 002

- **`{role}`** is the caller's active role. Directory pages exist for `director`, `administrator`,
  `finance_officer` (read-only, needs `tuition`) and `teacher` (only students in reach). Pages that
  change data exist only for `director` and `administrator`; any other role gets the Arabic 403.
- **Another school's or unknown ids** answer 404. **A same-school id outside the caller's reach**
  answers 403 with no record data in the page.
- **Contact data** (numbers, emails, verified state, the call action) is rendered only for a caller
  holding `contact_visibility`. Without it the markup is not emitted at all (not hidden by CSS).
- **Phone numbers, emails and school IDs** are rendered inside `<bdi dir="ltr">` (constitution I,
  009 #30); digits follow the school's digit setting.
- **The call action** is a `<button>` that opens the **call sheet** (a `<dialog class="sheet">`, 009
  #36) holding the guardian's name and relationship ("الأم — فاطمة"), the number, the verified chip
  (009 #24 neutral, "غير موثّق" when unverified) and one primary button (009 #1) that is a plain
  `<a href="tel:+E164">` ("اتصال"); the partial lets the caller add attributes to that link (004 adds
  `data-attempt`). Two taps from the student record (SC-004). Without JavaScript the
  button is a link to the guardian anchor with the same content (a `:target` dialog).
- **Chips** (009 #24) are all `neutral` with a word (student status; "غير موثّق"; import row:
  جاهز، يحتاج مراجعة، خطأ): #24 has no other workflow kinds, and meaning never rests on colour.
- **Advisory conflicts** (`possible_duplicate`, `phone_in_use`, `last_guardian`) re-render the
  form with a banner (009 #33, warning) listing the matches and one extra checkbox (009 #10) for the
  confirmation; the same fields are resent. Nothing is saved on the first submit.
- **Changes that end, change from a date or correct** use a dialog (009 #35) with a required
  reason of at least 3 characters.
- **Search** is a plain GET form (`?q=`), enhanced with `hx-trigger="input changed delay:250ms"`
  (009 #7).
- **Lists below 600 px** render rows (009 #22) instead of tables (009 #31).

## Directory and student record

| Method & path | Roles | Purpose | Spec |
|---|---|---|---|
| `GET /s/{slug}/{role}/students` | director, administrator, finance_officer, teacher | Directory: search box, status filter (segmented, 009 #13: current, archived, all), attention filter (office only: بلا ولي، بلا رقم، رقم غير موثّق، علاقة غير موثّقة، بلا دافع). Rows: avatar (#26), name as entered, school ID, status chip, primary guardian. A guardian match shows "عبر: الأم فاطمة". Empty state (#37) when nothing matches | FR-009, FR-010, US2 |
| `GET /s/{slug}/{role}/students?q=&status=&attention=&cursor=` | same | The same page, or with `HX-Request` the rows only | US2 |
| `GET /s/{slug}/{role}/students/new` | director, administrator | Enrolment form. Starts with "ابحث قبل الإضافة" (a search that lists existing students, including archived ones with a "إعادة تسجيل" action, FR-018). Sections: student (name, Latin spelling, sex, date of birth, school ID, adult learner, status), guardians (each: pick an existing guardian by search, reuse a person such as a teacher, or enter a new one; relationship, number, email, language; priority; three flags with the receives-attendance box on by default; verification box with the document kind) | FR-001, FR-005, US1 |
| `POST /s/{slug}/{role}/students` | director, administrator | Create (one transaction). Success redirects to the record. 409 conflicts re-render the form (see above). Errors are shown per field (#40) | US1 |
| `GET /s/{slug}/{role}/students/{studentId}` | all with directory access | Student record: page header (#21) with name and status chip; tabs (#18): **نظرة عامة** (details list #30: school ID, name, Latin spelling, sex and date of birth for the office, status and since when, account state), **أولياء الأمور** (rows in priority order, each with relationship, name, verified chip, flags for the office, a scheduled-change line, and the call action), **المجموعات** (from 003 through `EnrolmentPort::list_for_student`; the transfer action on this tab is 003's `…/office/enrolments/transfer`, and 002 never writes memberships), **السجل** (history). `?tab=` switches via htmx. Teachers get names, relationships and priority only | US1, US2, FR-019 |
| `GET /s/{slug}/{role}/students/{studentId}/edit` · `POST …` | director, administrator | Edit identity fields; a reason box appears when a field other than a name changes | FR-003 |
| `POST /s/{slug}/{role}/students/{studentId}/status` | director, administrator | Activate, withdraw, graduate or re-enrol, with the effective date (today or earlier) and a reason; a dialog (#35). A withdrawal also ends the student's group memberships through 003's `end_enrolments_for_student` in the same transaction. Returns the record header fragment | FR-017, FR-018, US5 |
| `POST /s/{slug}/{role}/students/groups` | director, administrator | Add pupils to a group: `student_ids`, `group_id`, `starts_on`, `capacity_override_reason`. The dialog opens from the groups tab of a record and from the list's selection bar (`GET …/students/groups?id=…`). The enrolment form and the status dialog have the same optional group field | FR-024 |
| `GET /s/{slug}/{role}/students/{studentId}/history` | office, teacher (no flags) | The history tab: status changes, link periods, number changes and verifications, groups from 003; newest first, paged by cursor | FR-019 |

## Guardian links

| Method & path | Roles | Purpose | Spec |
|---|---|---|---|
| `GET /s/{slug}/{role}/students/{studentId}/guardians/add` | director, administrator | Bottom sheet or page (#36): search existing guardians and people ("هل هي نفس الشخص؟" for a teacher), or enter a new guardian; relationship, priority, flags | US1-2 |
| `POST /s/{slug}/{role}/students/{studentId}/guardians` | director, administrator | Add the link | FR-006 |
| `POST /s/{slug}/{role}/students/{studentId}/guardians/{guardianId}/change` | director, administrator | Change relationship, priority or a flag from a date (date picker #9; the server refuses a date before today), with a reason. Shows the effect: "من 1 سبتمبر: الأم دافعة" | FR-007, US4 |
| `POST /s/{slug}/{role}/students/{studentId}/guardians/{guardianId}/end` | director, administrator | End the link from a date with a reason; warns when it is the last current guardian of an enrolled minor | US4-1 |
| `POST /s/{slug}/{role}/students/{studentId}/guardians/reorder` | director, administrator | Save the priority order (up/down buttons; no drag needed) | US1-4 |

## Guardians

| Method & path | Roles | Purpose | Spec |
|---|---|---|---|
| `GET /s/{slug}/{role}/guardians` | director, administrator | Guardian search (name; number with `contact_visibility`); rows show the number of children | FR-009 |
| `GET /s/{slug}/{role}/guardians/{guardianId}` | director, administrator | Guardian record: details (#30), children with relationship and flags, number and its history, shared-number notice ("يشترك في هذا الرقم …"), account state with a link to 001's invitation page (`/s/{slug}/{role}/admin/people`) | FR-005 |
| `POST /s/{slug}/{role}/guardians/{guardianId}` | director, administrator | Correct name, language, email (email needs `contact_visibility`) | FR-005 |
| `POST /s/{slug}/{role}/guardians/{guardianId}/number` | director, administrator with `contact_visibility` | Change the registered number; reason required; the new number is unverified | FR-007, US4-3 |
| `POST /s/{slug}/{role}/guardians/{guardianId}/verify` | director, administrator (the "number" tick needs `contact_visibility`) | Desk verification: document kind (radio #11: بطاقة التعريف، دفتر العائلة), tick which links it covers and, with the grant, the number; the guardian's identity is always stamped. Nothing asks for the document number | FR-008 |

| `GET · POST /s/{slug}/{role}/guardians/{guardianId}/merge` | director, administrator | Merge this duplicate into another guardian: pick the kept one (`?q=`), review (`?into=`) the children, the links and the invitation concerned, then a reason and, when the flags of a shared child differ, whether to unite them | FR-026 |

## Duplicates

| Method & path | Roles | Purpose | Spec |
|---|---|---|---|
| `GET /s/{slug}/{role}/students/duplicates` | director, administrator | Pairs not yet reviewed, side by side (name, date of birth, school ID, status, guardians' names) | FR-014 |
| `POST /s/{slug}/{role}/students/duplicates/resolve` | director, administrator | "ليسا الشخص نفسه" or "نسخة مكررة" (the extra record is archived through a status change with the reason "duplicate"), with a reason | FR-014 |

## Import

Every page below is for `director` and `administrator`. Numbers in an import need
`contact_visibility`; without it the preview says the phone column was ignored and nothing in it is
stored.

| Method & path | Purpose | Spec |
|---|---|---|
| `GET /s/{slug}/{role}/students/import` | Start page: history of batches (file name, date, who, counts, FR-015), the file picker (#41 `ui::file_picker`) and the **mapping** step (a table of selects #8: each column to a field, suggestions from the header, a date-format choice #13). The island reads the file in the browser and the mapping is confirmed here, because creating the batch needs the date format and the row count. CSV: UTF-8 or Windows-1256, `,` `;` or tab. XLSX: first sheet | FR-013, FR-015 |
| `GET /s/{slug}/{role}/students/import/{batchId}` | One batch. While `uploading`: the progress line; an upload interrupted before analysis is cancelled and started again from the start page. When `analysed`: the **preview** (below). When `applying`: the progress and a "متابعة" button. When `completed` or `cancelled`: the summary, with a row list of outcomes | US3 |
| `GET /s/{slug}/{role}/students/import/{batchId}/rows?filter=&cursor=` | Preview rows, 50 per page, server-rendered table (#31; rows below 600 px): row number, student name, status chip (جاهز، يحتاج مراجعة، خطأ), issues in Arabic, proposal ("ربط بالولي الموجود: فاطمة"), decision selector. Filter segmented (#13): الكل، مراجعة، أخطاء | FR-014, US3-1, US3-2 |
| `POST /s/{slug}/{role}/students/import/{batchId}/decisions` | Save decisions (create or skip) for rows on the page; htmx returns the updated rows | US3 |
| `POST /s/{slug}/{role}/students/import/{batchId}/confirm` | Confirm. A dialog (#35) states the counts that will be created. Refused with the list of undecided rows while any remain | FR-013 |
| `POST /s/{slug}/{role}/students/import/{batchId}/cancel` | Cancel; nothing was created (US3-3) | US3-3 |

| `GET /s/{slug}/{role}/students/import/{batchId}/left-out.csv` | The rows that will not be created (errors, and rows decided `skip` or undecided) with their reasons, before confirming; empty of names afterwards, so the page offers it only on the preview | FR-031 |

### Island JSON endpoints

The island (`static/js/import.js`, at most 6 KB compressed, loaded on the import pages only) calls
these same-origin JSON endpoints with the sign-in cookie (001 `auth_sessions`). They run the same app functions as the
API and return the same bodies as the matching operations of `openapi.yaml`; the Origin check
applies.

| Method & path | Same as API |
|---|---|
| `POST /s/{slug}/{role}/students/import/batches` | `POST /student-imports` |
| `PUT /s/{slug}/{role}/students/import/{batchId}/chunks/{n}` | `PUT /student-imports/{id}/chunks/{n}` (≤ 50 rows) |
| `POST /s/{slug}/{role}/students/import/{batchId}/analyse` | `POST …/analyse` |
| `POST /s/{slug}/{role}/students/import/{batchId}/apply` | `POST …/apply` (the island repeats it until `completed`; it is safe to leave and resume) |

## Family and student views

These fill sections of 001's pages; they add no new top-level navigation.

| Method & path | Role | Purpose | Spec |
|---|---|---|---|
| `GET /s/{slug}/guardian/child/{studentId}` | guardian | Not a new page: 001 owns this route (its handler in `web/family.rs`); 002 supplies the "Profile" partial `_child_profile.html` that the handler includes at the top: name, school ID, date of birth, status, relationship, groups (003). 403 when there is no current link; a withdrawn child shows with the chip "غير مسجّل" and history only | US2-4, constitution III |
| `GET /s/{slug}/guardian/` | guardian | The child chooser (001) lists children from 002's `RelationshipProvider`; each row shows the child's name and status | SC-005 |
| `GET /s/{slug}/student/profile` | student | The student's own record: name, school ID, date of birth, groups. No guardian information | FR-016 (001) |
| `GET /s/{slug}/administrator/` and `/director/` | administrator, director | Fill 001's `enrolment_queue` `HomeSection` (and the guardian home's `children` section from `guardian_children`): applicants and students needing attention (no guardian, no number, unverified), 20 at most, each linking to the record | FR-017 |

## htmx fragments

| Fragment | Trigger | Returns |
|---|---|---|
| `GET …/students?q=` | Typing in the search field | Directory rows |
| `GET …/students/{id}?tab=` | Tab link | The tab panel |
| `POST …/students/{id}/status` | Status dialog | The record header and the guardians panel |
| `POST …/guardians/{guardianId}/verify` | Verify dialog | The guardian row with the new verified chip |
| `POST …/students/import/{batchId}/decisions` | Decision selector | Updated preview rows |
| `GET …/guardians/add?q=` | Search inside the add-guardian sheet | Candidate rows (guardians and people) |
