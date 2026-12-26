# Data model · 051 simpler navigation

No table, column, migration or SQL function changes. Everything below lives in code or on the device.

## Entry (`nav::Entry`, static)

| Field | Meaning |
|---|---|
| `id` | Stable id: `home`, `notification-center`, `today`, `week`, `students`, `groups`, `staff` (teachers), `employees` (everyone else), `messages`, `tuition`, `admin`, `attendance` |
| `label`, `icon` | Fluent key and sprite icon; `week` and `groups` have a teacher label |
| `roles` | Roles that have the entry (FR-001, FR-002) |
| `foot` | Set for `admin` only |
| `count` | Which figure it carries, if any (FR-015) |
| `tabs` | Ordered list of Tab; one tab means no row |

## Tab

| Field | Meaning |
|---|---|
| `id`, `label` | Stable id and Fluent key. A page keeps the id it has today, and an id is never reused (contract) |
| `path` | The page it opens, under `/s/{slug}/{role}/` |
| `also` | More owned paths: views, records and forms reached from it |
| `action` | The `domain::Action` the page checks |
| `roles` | Only when the policy is wider than the place, with the reason beside it |
| `count` | Its share of the entry's figure |

## Administration row

A Tab with a group key (`school`, `year`, `accounts`, `rules`) and an optional hint key.

## Rules

- A tab shows when `domain::can` allows its action. An entry shows when a tab does, and opens the first one (FR-003).
- The current entry and tab are those with the longest owned path that is the page's path or its parent; `within(id)` overrides it (R2).
- A path belongs to one tab only, checked by a test (FR-027).
- Runtime facts also decide: the suggestion box and group chat opt-ins, the scanner grant, and a teacher's cover coordination, read as today.

## Menu counts (computed, never stored)

| Field | Type | Who gets it |
|---|---|---|
| `notifications` | integer | office |
| `today.lateRegisters`, `today.absentToCall`, `today.uncovered` | integer | office |
| `behaviourNotes` | integer | director |
| `messages` | integer | everyone |
| `myRegisters` | integer | teacher |

A figure the person may not have is absent, never zero.

## On the device

`manbitna:menu-note:051` = `seen` in the browser, and the same key in each app's preferences. It holds nothing about the person.
