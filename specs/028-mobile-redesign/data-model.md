# Data model: mobile school office redesign

No table, column or migration.

## Scoped scan decision (derived, not stored)

| Condition, checked in order | Result |
| --- | --- |
| School switch off, cancelled, submitted, or before the window opens | refused, as today |
| Inside the scan window | accepted, alert |
| After the window, actor may still mark by hand, at most 30 minutes after close | accepted, alert |
| After the window, actor may still mark by hand, later than that | accepted, no alert |
| Otherwise | `closed` |

The window closes at the session end, or in a daily register at the later of the end and the cutoff. Alerts still require the school's arrival setting and flagged linked guardians. The attempt and the mark are recorded as today, so lateness is readable from `scanned_at` against the session.

## Client state

- **Occurrence reference**: session id and date plus the origin (screen, selected day, filters, scroll). Lives in the navigation stack.
- **Scanner context**: entrance, or one session id. Cleared on exit, background, school or identity change.
- **Audience selection**: category, recipient type, ids. Saved with the 005 draft.
