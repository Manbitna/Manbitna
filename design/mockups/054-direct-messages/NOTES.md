# 054 · Direct messages: mockup notes

Status: approved by the founder on 2026-12-26 after five rounds, with the recommended answers to the open
questions. Spec: `specs/054-direct-messages/`. No product code yet.

Open `index.html` over HTTP from the repo root. `overview.png` is the whole page. Fictional school.

## Screens drawn (web, Android, iPhone)

1. «الرسائل» as one chat list (office).
2. New message: web dialog, phone bottom sheet (office and teacher reach).
3. Search: conversations, people without a conversation, message text.
4. «مراسلة» on a teacher record, the card with your own conversation, and «الملف» back from the chat.
5. Teacher list and conversation.
6. Guardian list and conversation.

## Entry points

The Messages tab, the «رسالة جديدة» button, search in the list, «مراسلة» on a teacher, employee or
guardian page, a push.

## What the product already gives

Private threads (005: notice replies, office enquiry, teacher to guardian, logged review), rooms,
unread counts, live updates and message search (031), the Messages destination (033, 051).
Missing: any person to person message between staff, and office to guardian without a notice.

## Decided (founder, before round 1, 2026-12-26)

- Office (director, administrator, finance) reaches all staff and guardians. Teachers reach all staff,
  and guardians of their own classes.
- Students are a later feature.
- An office member's direct message is personal to the two people. Others open it only with a recorded
  reason (005 FR-014). The office enquiry queue stays as it is.
- One chat list. Announcements keep their own tab.

## Open questions (drawn answers are the recommendation)

1. May a guardian start a direct message? No. They reply, and keep the office enquiry.
2. One conversation per pair of people, or per child? Per pair. Existing per-child threads stay as they are.
3. Do old private threads (notice replies, enquiries) sit in the same list? Yes, with their own rules.
4. Do notice discussions move into the chat list? Yes, as drawn.
5. Read receipts («قُرئت»)? No.
6. Does switching group chat off (031) also switch off direct messages? No.
7. Someone who has not joined the app yet? Listed, marked «لم ينضم بعد», with call instead of send. Not drawn.
8. Reporting a direct message? It goes to the director and uses the logged review. Not drawn.
9. Push and email? Generic push, mute per conversation; email follows the 050 switch.

## For the spec

- Amends 005 FR-013/FR-014, 031 FR-004/FR-012 and 033 FR-015.
- Demo seed with direct messages, demo mailbox port for push and email, Android and iPhone parity,
  MCP parity for the director, push events.
- Access tests: a third person never reads a conversation, teacher reach ends with the assignment,
  no cross-school people in the picker, operator impersonation is audited.

## Decided (founder, round 1)

- Too many filter chips. The list keeps «الكل» and «غير المقروءة»; الخاصة، المجموعات، الاستفسارات and
  للتولّي move behind a filter button (web menu, phone sheet).
- The mockup page did not scroll. Fixed: `conversations.css` locks the page height for the real workspace.

## Decided (founder, round 3)

- The redrawn group picker is approved.
- «رسالة جديدة» is one list: search, then «مجموعة جديدة», «إعلان», «نقاش رسمي» as rows, then people by
  section. No chips. Typing hides the three rows and keeps matching people.

## Decided (founder, round 4)

- Filter rows follow the app's settings row: green icon tile, label, chevron.
- Unread badges must be centred. `conversations.css` `.conv-unread` needs the same care when built.
- Group picker: no separate «موظفون بالاسم». «جميع موظفي المدرسة» is the parent at the top; ticking it
  takes all staff, opening it lets you pick by name.
