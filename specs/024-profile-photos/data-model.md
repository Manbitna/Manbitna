# Data model — School profile photos

## Portrait revision

| Field | Constraints |
|---|---|
| `school_id` | Derived from established request context. Tenant isolation is enforced by forced RLS. |
| `person_id` | Composite reference to the person in the same school. Shared across that person's eligible records and memberships within the school. |
| `id` | Server-issued revision UUID. Never reused. Exposed as `revision` on image URLs. |
| `present` | True for adds and replacements. A clear event has no object. The object key is derived from school, person and revision. |
| `position` | Database identity used to order a person's changes even when timestamps match. |
| `actor_id` | Membership in that same school. |
| `changed_at` | Server timestamp. |
| `reason` | Required operation reason identifying enrolment, staff creation, invitation, an office change or a fictional demo seed. |

Changes append a revision under a per-person transaction lock. The latest committed revision is the current state. Clear operations append a removal only when a portrait exists. A replaced or cleared revision does not resolve through the application even if its object is retained for the agreed retention process.

Write the new object with a fresh key before committing its reference and subject mutation. A failed store leaves the SQL transaction uncommitted. A key whose database commit outcome is unknown is inaccessible without a committed current revision. Reconcile interrupted writes and prune retired bytes through the school's retention process, keeping attributable event metadata. Demo copies become inaccessible on reset and R2 expires demo objects after seven days.
