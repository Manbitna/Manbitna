# Data model for 058

| Record | Existing state used by 058 |
| --- | --- |
| Student | Names, birth date, sex, insurance, school number, photo and lifecycle history. Inline edits touch only the four displayed editable facts. Reuse the insurance and student correction rules. |
| Guardian | Name, language, email, identity verification and account state. Retain the separate contact permission for guardian email edits. The phone has its own confirmation and dated history. Missing phone, unconfirmed phone and no contact access are distinct states. |
| Guardian link | School, student, guardian, relationship, priority, attendance notifications, fee visibility, payer status, effective period, verification and attribution. Eligibility for granted access still follows existing role and verification rules. |
| Group and progress | Existing memberships, teacher assignments, capacity, calendar and period results. The desktop layout changes presentation of these records. |

An edit draft lives in the page and has no effect until Save succeeds. A permission change carries the child's link, the three submitted values, effective date and reason. Use the existing period replacement rules, including existing validation of intervals and payer responsibility. Preserve recorded prior charges.

An order draft carries the expected sequence of current link IDs and the desired sequence of guardian IDs. Under the student lock, load active links, check the expected sequence and require a complete permutation. Replace only moved periods using the school's current local day. Preserve verification, flags and scheduled ends. Keep the existing `reorder` history marker and audit actor, request timestamp, the staff reason and previous/new positions, including repeated saves on the same day. Cancel, no-op, stale, invalid and denied requests leave stored records untouched. No new persistent entity is planned.
