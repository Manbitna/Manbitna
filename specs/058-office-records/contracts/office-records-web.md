# Desktop web contract

Existing school and role routes remain the entry points for the student overview and guardian tab, guardian directory and record, office group roster and student progress. Keep existing navigation, print targets and permission checks. See [the approved screens](../../../design/mockups/058-office-records/index.html).

| Action | Contract |
| --- | --- |
| Edit a profile | Replace only displayed editable values with the corresponding app controls. Keep the focus order and card geometry. Cancel restores the read view. A validation error retains the draft and points to the problem. Confirm required reasons before writing. |
| Edit link permissions | Submit the three flags together through existing dated link validation. Require effective date and reason. Refresh the link on success. A scheduled change leaves the current flags visible until it takes effect. |
| Save contact order | Extend the existing web POST ending in `/guardians/reorder` with repeated expected active link IDs in view order and a reason alongside the desired guardian IDs. Malformed or incomplete values fail validation. A stale snapshot returns a conflict with the current list and allows staff to review again. Success returns to the guardian tab with the committed order. Legacy clients retain their existing contract. |
| Search, filter, select or print | Preserve the current data view query and selection behavior. An unconfirmed phone filter excludes missing numbers. Restricted users cannot infer contact information from a count, filter, invitation hint or print. |
| Invite or call | Reuse current permission checks and the shared invite and call flows. The roster invite concerns a guardian. Use the shared missing-email flow when permitted. |
| Change report period | Keep the existing period kind and navigation links and preserve period selection when printing. The desktop office summary shows one period. Other progress views retain their data and actions. |

Menus fit the viewport and return keyboard focus to the trigger on Escape. Narrow desktop uses smaller gutters and rail, then stacks supporting sections as needed. Keep primary actions visible and constrain table overflow locally if needed. No page-level overflow at the specified widths.
