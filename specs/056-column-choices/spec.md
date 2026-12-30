# Feature Specification: Column choices and sorting

**Feature** `056-column-choices` · **Created** 2026-12-27 · **Status** Approved

People who use the same list for different jobs need different details. Start with the fields most useful for the job. Let each person change them and keep that choice on this device. The [approved mockups](../../design/mockups/056-column-choices/index.html) show the student directory on web, Android and iPhone. The [review notes](../../design/mockups/056-column-choices/NOTES.md) record the decisions.

## User Scenarios & Testing

### User Story 1 - Set up a list once (Priority: P1)

An administrator usually calls guardians. A colleague checks school IDs. Each wants to see the right information when opening Students, even on a shared computer.

**Why this priority** — A useful first visit and a reliable way back to personal choices solve the crowding problem.

**Independent test** — Use two office accounts in the same browser. Change the first account’s columns, reopen the list, switch accounts and return.

**Acceptance scenarios**

1. **Given** a first visit to enrolled students, **when** the directory opens, **then** it shows name, group, guardian and status. School ID and insurance start unchecked. No setup prompt appears.
2. **Given** an active search and group filter, **when** the administrator opens the columns icon, unchecks guardian and checks school ID, **then** the sample changes immediately. Cancel leaves the table unchanged. Save swaps those columns and preserves the results.
3. **Given** saved choices, **when** the administrator reloads, changes filters or returns later, **then** those choices remain. The colleague still sees their own layout. Restoring recommendations and saving removes only the first administrator’s override for this list and layout.

### User Story 2 - Choose what fits on a phone (Priority: P1)

A staff member checking pupils at the door needs group and school ID under each name. A colleague needs the guardian instead.

**Why this priority** — The same directory must stay readable on a phone without adding a third line.

**Independent test** — Repeat the following on narrow web, Android and iPhone, then reopen the wide web table.

**Acceptance scenarios**

1. **Given** the recommended phone layout, **when** the user taps the columns icon, **then** a bottom sheet shows individual checkboxes. Group and guardian are checked. Name and status are fixed.
2. **Given** the user replaces guardian with school ID, **when** they save, **then** the second line shows group and ID. Closing and reopening the app preserves the choice. The wide table keeps its own choices.
3. **Given** the same layout, **when** the user switches to «يحتاجون متابعة», **then** the missing requirement takes priority. Returning restores group and ID without another setup step.

### User Story 3 - Sort and return to the original order (Priority: P1)

An office worker groups pupils by class, reverses that order and returns to the school’s usual list without clearing a search.

**Why this priority** — Users need a way to undo a sort without losing their place in the task.

**Independent test** — Use a filtered directory with repeated groups, several pages and two selected pupils. Activate the group heading three times.

**Acceptance scenarios**

1. **Given** no explicit sort, **when** the user clicks the group heading successively, **then** the whole result sorts ascending, descending and finally in its original order. Both pupils stay selected.
2. **Given** a descending group sort, **when** the user activates school ID, **then** IDs sort ascending and only the ID heading indicates an active sort. Hiding ID and saving restores the original order.
3. **Given** an active sort, **when** the user loads more results, reopens the same address or prints the list, **then** the same order applies. A fresh visit without an order starts in the list’s usual order.

### User Story 4 - Check insurance only when needed (Priority: P1)

An office worker filters an employee directory for uninsured staff. They can add the insurance column for a check and remove it again for a general contact list.

**Why this priority** — Insurance takes space and has a restricted audience.

**Independent test** — Repeat with Students, Teachers, Employees and People. Compare both printouts and check an account without insurance access.

**Acceptance scenarios**

1. **Given** an authorized office user, **when** they filter by insurance with the column hidden, **then** matching rows and counts stay the same when they show or hide it. The PDF names the active filter and includes the insurance column only when chosen.
2. **Given** a person without insurance access, **when** they open a list previously customized by an office user, **then** insurance is absent from choices, samples, rows, sorting, filters, actions and print.

### User Story 5 - Name a printout (Priority: P2)

An office worker prints an uninsured-pupils list for a meeting and names it for that purpose.

**Why this priority** — The usual list name often does not say why the sheet was printed.

**Independent test** — Print a filtered list with a changed title, then print it again.

**Acceptance scenarios**

1. **Given** any shared list with Print, **when** the user activates Print, edits the title and confirms, **then** the PDF heading is the typed title and the filter line under it is unchanged.
2. **Given** the previous print, **when** the user prints again, **then** the prompt shows the usual title.

### Edge Cases

- An empty result still allows column changes. Show field names in the sample without borrowing a row from another search.
- If all optional fields are off, keep the identity and required facts. Leave the phone’s secondary line empty when it has nothing to show.
- A changed role, withdrawn grant or removed field can invalidate a choice. Ignore unavailable fields immediately. If no saved choices still apply, use the authorized recommendations.
- If the user cannot save on this device, keep the current layout for the open page and explain that it will not be remembered. Corrupt preferences fall back to recommendations.
- A list with one fixed layout has no picker. An ordinary empty result alone does not remove a useful picker.

## Requirements

### Functional Requirements

#### Lists and recommendations

- **FR-001** Every shared data view in [046](../046-data-views/spec.md), including later uses of that component, MUST apply these rules. Offer the picker only if the current role and view have at least one field the user can change. Operator lists remain web only.
- **FR-002** Each list MUST define its fixed, recommended and additional fields for each role and layout before release. Fixed fields identify the row and show what the user needs to act safely. Recommended fields start checked and can be removed. Additional fields start unchecked. Preserve the list’s field order and the existing six-data-column limit on web. Selection, row links and actions retain their existing behavior.
- **FR-003** Apply the following defaults. The [046 list inventory](../046-data-views/contracts/lists.md) and each feature’s access rules determine which facts are available. For lists without a more specific default, start with the existing primary and secondary information that identifies the task. Keep reference numbers and administrative details optional unless needed to distinguish records. Record the exact field decisions for each list in the planning contract.

| List | Always present | Recommended if available | Initially off |
| --- | --- | --- | --- |
| Office students | Name and status | Group, guardian | School ID, insurance |
| Students needing follow-up | Name and missing requirement | Group, guardian where space permits | School ID, insurance |
| Office group roster | Name and status | Birth date, guardian | School ID |
| Teachers and employees | Name and any required action state | Existing role or assignment details | Insurance, optional identifiers |
| People | Name | Birth date (FR-020), relation, email | Access status, insurance |
| Payment queue | Payer and amount due | Due date when available | Secondary references |
| Day list | Day, time and event identity | Group or location when available | Secondary references |

#### Choosing and remembering fields

- **FR-004** Place one icon-only columns button between filters and Print on all layouts. Use the same columns glyph, no visible title or tooltip, a target of at least 44 × 44 and a localized accessible name such as «اختيار الأعمدة». Tint the button when choices differ from the recommendations. Keep the existing selection bar while selecting. Amends 046 FR-015.
- **FR-005** Open a centered dialog on desktop and a bottom sheet on narrow web and both apps. Show each field separately, with fixed fields visibly checked and locked, and mark recommended options «مقترح». Show a live sample using the first permitted result in the current order. The sample MUST follow the layout being edited.
- **FR-006** Save applies the draft. Cancel, close, Escape and platform dismissal discard it. «استعادة المقترح» restores the draft defaults. Saving those defaults removes the override so later recommendations apply. Closing returns focus to the trigger. Changes MUST preserve search, view, filters, loaded rows and selection, subject to FR-013 when order changes.
- **FR-007** Remember choices separately by school, signed-in account, active role, list and wide or compact layout on this device. Filters and named views share the list preference. Temporary view requirements override it without rewriting it. Switching layouts, languages or accounts MUST NOT overwrite another choice. Store only field choices and their scope. Never save record contents or put personal column preferences in shared addresses.
- **FR-008** Recheck access for choices, preview, displayed fields, sorting and print on every request. A saved preference cannot confer access. Ignore unknown or forbidden choices. Use recommendations for newly introduced fields and keep existing valid choices. Never combine data across schools.
- **FR-009** Keep wide rows at 56 px and compact rows at 72 px or more at standard text size. Compact layouts join selected details in list order under the name, on at most two lines, with an ellipsis for overflow (009 FR-040). Preserve the status and action areas, allow larger accessibility text and keep the record reachable. In student follow-up, show the missing requirement instead of status on wide web and instead of optional details on phones. Omit the compact picker when no choices can affect that view. These rules amend 046 FR-005 and FR-032 for optional details.

#### Sorting and filters

- **FR-010** Every visible data heading on a web table MUST cycle through ascending, descending and no explicit sort, in that order. A different heading starts ascending and replaces the previous sort. Selection and action headings never sort. Compact rows have no headings and gain no additional sort control. Existing phone ordering controls remain available. Extends 046 FR-019.
- **FR-011** Use paired arrows for inactive headings and a single up or down arrow with school tint for the active heading. Indicate the current direction and next action to screen readers. Enter and Space MUST perform the same cycle as a click and leave focus on that heading.
- **FR-012** Sort the full filtered result before dividing it into pages. Compare dates by time, amounts and numbers by value, and displayed text by the reader’s language with numeric parts in natural order. Empty values come last in both directions. Ties keep the list’s stable original order. For grouped lists, preserve the day headings in calendar order and sort the rows within each day. Clearing the sort restores the exact default sequence for the same results.
- **FR-013** Keep explicit web order in the page address per 046 FR-020. Clearing it removes the order from the address. Hiding the active column, losing access to it or switching to a view where it is unavailable clears the sort. Do not silently restore it when the column reappears. A sort change starts at the first page, preserving the view, search, filters and selected records, including selections beyond that page. Sorting is independent of remembered column choices.
- **FR-014** In shared web data-view dropdowns, both inline and in narrow filter sheets, center the 20 px chevron vertically. Inset its box 8 px from the trailing edge, left in Arabic and right in French and English. Reserve 36 px at that edge for the icon and gap. Long values MUST truncate before the icon. Clicking the chevron opens the dropdown. Keep existing filter behavior and keyboard operation.

#### Insurance, print and access

- **FR-015** Insurance MUST be optional and unchecked by default in Students, Teachers, Employees and People on all layouts. Only authorized office users can choose it. Hiding it MUST NOT change anyone’s status, history, permitted actions or filters. A person to whom insurance does not apply has no status. This amends [049](../049-insurance-status/spec.md) FR-006 and FR-013 on visibility and preserves FR-008 and FR-014.
- **FR-016** Directory PDFs MUST include insurance only when the printing user has access and selected that field in the originating layout. An active insurance filter is still named in the document. Preserve the prescribed student and roster fields, including the student birth date and current guardians. Other wide lists print the chosen fields plus required document fields. Other phone choices leave the standard PDF columns unchanged. Exclude controls. Amends 046 FR-024 and 049 FR-007.
- **FR-017** Print the selected records or, without a selection, the full authorized filtered result in the active order. Preserve existing print limits, totals, day headings, audit and access checks from [045](../045-printable-documents/spec.md) and 046 FR-023 through FR-027. A hidden field MUST NOT change search matches or counts.
- **FR-019** Activating Print on a shared list MUST first ask for the document title, prefilled with the list's usual title, in a centered dialog on desktop and a bottom sheet on narrow web and both apps. Confirming prints, and Enter on web confirms. Cancel, close, Escape and platform dismissal print nothing. An empty or blank title uses the usual one. The title is at most 120 characters, applies to that document only and is never saved, put in an address or recorded in the audit entry. Without scripting, Print keeps the usual title. It changes only the heading of list PDFs, not receipts, reports, cards, file names, filters shown under the title, or access. Amends 046 FR-023.
- **FR-020** The People list MUST offer the birth date as its second column, right after the name, checked by default and removable. It comes from the person’s student record, shows «–» when there is none, and appears in the phone row by default. Access status («حالة الوصول») MUST be optional and unchecked by default there. Only roles that can already open the People list see either, and the printout follows the choice.
- **FR-018** Support Arabic RTL first, French and English, keyboard navigation, visible focus, screen readers and the existing web experience without scripting. Android and iPhone MUST ship together under [017](../017-ios-app/spec.md). Keep the first row visible at the reference sizes in 046 FR-002. Use fictional demo data only.

### Key Entities

- **List layout** — The ordered fields, fixed facts and initial checks for a list in the user’s role and available space.
- **Personal choice** — The user’s saved field selections for one list and layout on one device.
- **Current order** — One heading and direction for the current results, or the list’s original order.

## Success Criteria

### Measurable Outcomes

- **SC-001** At least four of five office users replace guardian with school ID and restore the recommended layout without help within one minute on their first attempt.
- **SC-002** Every eligible list has documented recommendations. Across web, Android and iPhone, a saved choice survives reopening and zero choices carry over to another account, school or role in the shared-device checks.
- **SC-003** Three activations of each sortable heading reproduce the initial row sequence exactly on unchanged data. Across a multi-page test with ties and empty values, no record is skipped, duplicated or lost from selection.
- **SC-004** In all four directories the eight combinations of directory and insurance visibility produce the expected office PDF columns. Unauthorized users see zero insurance fields in every tested surface.
- **SC-005** All three languages pass the dropdown spacing and click checks at wide and compact sizes. Both native apps and narrow web keep two-line compact rows at standard text size.

## Assumptions

- Scope covers shared lists. Timetable grids, editable registers, unrelated form controls, drag reordering, named layouts and cross-device synchronization are outside this change.
- The insurance choice also governs that column in print. Other compact choices affect the screen only. Existing record pages, exports and grants stay unchanged.
- No new school records, personal facts, outbound communications or external operations are introduced. A private layout change has no recipient, so it sends no push, email or demo mailbox message. Existing fictional lists support the scenarios.
