# Choosing what to show

Round 2 was approved in Plannotator. The founder accepted the 8 px dropdown inset in round 3. The founder approved three-state sorting in round 4. The feature moved to 056 after approval because 055 was taken. These screens use fictional pupils and the office role. The iPhone sheet opens on the first visit so reviewers can compare it with Android. In the product every list would open directly.

## Review history

Icon-only buttons on web, Android and iPhone (decided, founder, round 1). The accessible name is اختيار الأعمدة. This revision also shows the desktop dialog open below the phone examples and replaces phone presets with separate checkboxes. Group and guardian start checked. Long combinations truncate on the second line.

The founder approved individual checkboxes and the open desktop example in round 2. Round 3 moved the chevron 4 px closer to the edge after founder feedback. It uses the shared form chevron in data view filters. Center the 20 px icon vertically and inset its box 8 px from the trailing edge (left in Arabic, right in French). Reserve 36 px for it and let clicks reach the native select. Carry this through to narrow web filters in the same spec. Chromium verified the inset and vertical alignment in both desktop examples and selection by group.

## Three-state sorting

Click المجموعة in the web table. The first click sorts ascending, the second sorts descending and the third clears the sort (decided, founder, round 4). Clearing restores the list’s original order within the current filters. The active heading shows a single arrow and exposes its direction to screen readers. Other headings show paired arrows.

This prototype sorts one column at a time. Choosing another starts ascending. Hiding the sorted field clears the sort. Selection stays with each pupil. Only the column choices persist after reload. Phone rows have no column headings, so this interaction applies to tables. For the spec, extend 046 FR-019 to sort the whole filtered result before pagination and keep the same order in print.

Chromium checks covered the three states, keyboard activation, selection, switching columns, school ID order and hiding the sorted column.

## Try it

In the web directory, select the columns icon beside Print. Replace وليّ الأمر with الرقم المدرسي. Watch the sample change, save and reload. The tinted button marks a personal choice. To go back, choose استعادة المقترح and save. Cancel discards the draft.

On either phone, tap the columns icon and check the details to show under each name. Switch to يحتاجون متابعة. The missing requirement takes that line until you leave the view. On desktop it replaces the status column. Search, group filtering on desktop, column sorting and desktop selection work in the prototype. Printing, record actions, the filter sheet and navigation are visual context only.

## Scope for the spec

- Where should this appear? Offer it only when the role has useful alternatives. For each list, keep identity and anything needed to act safely visible. The directory starts with name, group, guardian and status. A payment queue would keep the payer and amount due. A short settings list may need no control.
- How should choices travel? Remember field keys on this device for each school, account, role, list and layout. Share them across filters. Switching to a narrower layout should preserve the wide choice. Reset removes the override so later recommendations apply. The prototype simulates one account and separate devices in browser storage.
- What should print? Keep the prescribed student PDF fields from 045. Insurance is optional and starts unchecked in all four office directories. Include it in a directory PDF only when selected. For other lists that print visible fields, use the chosen web columns and retain required document fields. Other phone detail choices leave PDFs intact.

## What the spec needs to cover

046 already supplies the bar, row geometry, view changes and printing. Web has keyed columns. Android and iPhone currently compose a single secondary string. Both apps and narrow web would need the same detail choices. Keep recommendations usable without storage or JavaScript. Reapply choices after list updates. Drop unknown or unavailable fields and test role changes, shared devices and school switching. Check the row preview against the same permissions as the list. Store no record values.

No new school records, demo seed, mailbox delivery, push events or MCP operations proposed. Use localized labels and check keyboard focus, large text and Arabic with staff.

Chromium checks covered cancel, save, reset, search, sort, selection, the follow-up column and independent web and Android choices after reload. Phone frames simulate the apps. Native builds and PDFs remain untested. See the [feature specification](../../../specs/056-column-choices/spec.md).
