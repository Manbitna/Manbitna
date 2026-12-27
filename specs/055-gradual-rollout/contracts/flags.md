# Flag contract

Variations are the strings `on` and `off` (research.md).

| Flag | Default variation | Evaluated with | Used for |
|---|---|---|---|
| `voice-lessons` | off | `targetingKey` = `schoolId` | director setting, notification preferences, and every check below |
| `voice-lessons-teachers` | on | `targetingKey` = `teacherId`, `schoolId` | offering, starting, joining and keeping a lesson of that host |

- `schoolId` is the school UUID; `teacherId` is the host's membership UUID. Nothing else is sent (FR-009).
- A lesson is released when both are on. Pupils and guardians are evaluated with the lesson's host (FR-004).
- Both are declared disabled with no rules, so each serves its default: `voice-lessons` starts off everywhere. A flag must be enabled in the dashboard before its rules apply. OpenTofu ignores later changes to `rules` and `enabled` (FR-010).

## Dashboard recipes

- Release one school: on `voice-lessons`, enable and add `schoolId equals <id>` serving on.
- Percentage of schools: a rule with a rollout on `targetingKey` serving on.
- Narrow a school: on `voice-lessons-teachers`, in order: `schoolId equals <id> AND teacherId in [...]` on; `schoolId equals <id>` off.
- Percentage of teachers: `schoolId equals <id>` with rollout on `targetingKey` serving on; then `schoolId equals <id>` off.
