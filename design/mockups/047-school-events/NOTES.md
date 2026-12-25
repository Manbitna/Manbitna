# 047 · School activities: mockup notes

Folder name says "events"; the product and spec say activities («الأنشطة»).

Spec: `specs/047-school-events/` (2026-12-24). No code. Status: round 1 reviewed ("looks perfect"), one wording change applied.

Open `index.html` over HTTP from the repo root. `overview.png` is the whole page.
Story: Thursday 24 December 2026; a visit to the botanical garden on Tuesday 29 December, 36 pupils,
4 supervisors, answers due Sunday 27 December. Fictional demo school.

## Screens drawn

| Role | Web | Android + iPhone |
|---|---|---|
| Director, administrator | Activities list, new activity, supervisor picker, suggestions after publishing, activity page (students, supervisors), answer taken by phone, printable list | School tab entry, new activity, activity and its students |
| Guardian | (phone frames only) | Push, Home card, activity and answer, answered |
| Supervisor (teacher, staff, guardian) | (phone frames only) | Invitation card, students, activity group chat |

Not drawn: web pages for guardians and supervisors (same content as the phones), the child's page
section, the activity's «المحادثة» and «التفاصيل» tabs, edit and cancel, empty and error states, dark mode.

## Entry points

- Web: rail item «الأنشطة» in the planning section; optional Home card on the day (not drawn).
- Phones: School tab, planning section (033). Supervisors and guardians: Home card and push.
- Guardians never find an invitation in «الرسائل» (005 FR-029 to FR-036 rule for child-specific items).

## What the product already gives

- Data view for the list and the students (046), server PDF printing (045).
- Audience picker by class or person (031 FR-013), group chat (031), pushes and preferences (037),
  notification center (041), guardian recipient flags and contact permission (002, 005),
  answer-on-behalf pattern (038), cover desk for teacher sessions (004).

## Decided (founder, round 1, 2026-12-24)

- Screens approved.
- Do not call them «الفعاليات». Applied «الأنشطة» / «نشاط» Founder confirmed.
- The drawn answers to the open questions below are taken as the starting answers in the spec.

## Open product questions (recommended answer drawn)

1. Who can create an activity? Director and administrators only.
2. No answer by the deadline? With consent required, the child does not go. Without it, information only.
3. Is an in-app answer enough consent for an outing? Yes, with name and time. No signature upload.
   Confirm with the founding school.
4. Can guardians change their answer? Until the deadline; after it, only the office.
5. What does a guardian supervisor see? Names, class and answer. No phone numbers, no health notes.
   Access ends with the activity day. This is a new explicit grant (constitution III).
6. Who reads the guardian's note (for example an allergy)? Direction and confirmed staff supervisors.
   Health data: never in a push, a printed list, an export or MCP.
7. Group chat for families? Off by default. Supervisors' group on by default. Students never join (031).
8. Teacher supervisors with sessions that day? Flag and link to the cover desk; change nothing
   automatically.
9. Activity fees? Not in this version (would add 006 charges).
10. Roll call on the day in the app? Not in this version; the printed list has tick boxes.
11. Change or cancel after invitations? A new date or time asks guardians again. Cancelling needs a
    reason and notifies everyone invited. History is kept (constitution IV).
12. Adult pupils (18+)? They answer for themselves, as in 038 FR-012.
13. Office answers on behalf of a guardian? Yes, recorded with actor, time and channel.

## For the spec

- Demo seed: one upcoming activity with mixed answers, one past (`tools/seed/src/demo/`).
- Demo mailbox: invitations, reminders, changes and supervisor asks go through the demo senders.
- Android and iPhone screens in the same change (017 FR-003); MCP parity for the director (026).
- Push events and categories for 037; direction feed entries for 041.
- Access tests: other school; unrelated child; guardian supervisor limits and expiry; phone numbers
  without the contact permission.
- Supervisors' group and families' group reuse 031 rooms; decide whether membership follows the activity.
