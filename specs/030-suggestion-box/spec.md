# Feature Specification: School suggestion box

**Feature branch** `codex/030-suggestion-box` · **Created** 2026-12-16 · **Status** Draft for design review

**Input** A suggestion box primarily for teachers, possibly guardians and staff.

[Try the Arabic prototype](../../design/mockups/030-suggestion-box/index.html) locally. Send an idea, switch to the director, answer it and return to the teacher. Refresh resets the fictional school. The role switch simulates separate accounts.

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) adds an optional title to suggestions. Not built yet.

## User Scenarios & Testing

### User Story 1 - Suggest an improvement between lessons (Priority P1)

A teacher wants a few minutes between classes to change rooms. A single field makes it possible to propose the change without finding a recipient or choosing a category.

**Independent test** Submit from the teacher’s phone and reopen the box.

1. Given a current assignment, when opening the box beside the inbox, the teacher sees the school, sending role, name and who can read the idea before writing.
2. Given a valid idea, when delivery is confirmed, the teacher sees one dated entry marked received and the directors see it in their queue. A second teacher sees nothing from the first.

### User Story 2 - Give a decision (Priority P1)

A director reviews the oldest outstanding idea and explains what will happen. Teachers have a reason to return.

**Independent test** Start with two received ideas. Mark one under review and defer the other with an explanation.

1. Given an open idea, when the director starts review, the author sees that change on reopening. Reading alone changes nothing.
2. Given a decision without an explanation, when saving, the director gets a prompt and the item stays open. With an explanation it moves to answered and the author sees the decision and text together.

### User Story 3 - Invite another audience (Priority P2)

A director can extend participation when the school can handle more ideas.

**Independent test** Enable guardians alone, submit as a linked guardian and then disable guardians.

1. Given a guardian with two linked children, when submitting, no child is selected or attached. Office staff still have no entry point.
2. Given participation has been disabled, when a still-linked author returns, history remains readable without a compose action. After the last link ends even a saved link reveals nothing.

### Edge Cases

- A teacher who is also a parent has separate lists. Changing role or school clears the draft and visible details. A payer alone, unrelated family member, expired substitute or another school gets no access, even to counts.
- Two directors act on the same version. Only the first change takes effect. Show the newer state before allowing another action.
- A lost acknowledgement leaves the idea unconfirmed. Keep the text on the current form, recheck eligibility on retry and show the original receipt if already sent. Never resend in a different context.

## Requirements

### Functional Requirements

- **FR-001** Offer صندوق الاقتراحات beside the inbox on web, Android and iPhone. Teachers with a current teaching or cover assignment can submit by default. Directors may independently enable active non-director office staff and guardians with a current verified child link, initially both off. Record each change with actor, time and reason.
- **FR-002** Show the sending identity and explain that current school directors can see the name and idea before entry. Request general improvements only. Warn against names of pupils or personal details and direct urgent matters to the school directly. Accept one plain text field of 1–1000 characters after trimming. Show remaining space and explain invalid input without losing it.
- **FR-003** Confirm only successful delivery. Prevent duplicate records on repeat taps and retries of the same submission. Preserve unsent text during temporary connection loss while the same form stays open.
- **FR-004** Show authors only their own entries in the originating school and role, newest activity first with date, state and full detail on demand. Mark unseen responses until opened. Turning off submissions preserves existing author access while the relationship remains valid.
- **FR-005** Current directors alone manage the queue. Show open items oldest first and answered items most recently answered first. Distinguish an empty queue from a loading failure and offer retry on failure. Show author, role, time and text. Opening an item never acknowledges or changes its state for the author.
- **FR-006** Received → optionally under review → adopted or deferred. Both decisions require a private explanation of 1–1000 nonblank-trimmed characters. Adoption means a commitment, not completion. Preserve the original and every dated action. A director may append a corrected decision with explanation and reason. Authors see both versions. Reject stale actions.
- **FR-007** Recheck school, selected role and current authority on every read and action. Exclude content and counts from general search, inbox previews, exports and notifications. Generic optional pushes without content or counts are specified by [037](../037-mobile-push-notifications/spec.md). [041](../041-notification-center/spec.md) permits a generic submission alert inside the signed-in director's notification center with the same access checks. Omit suggestion text, author and counts from that surface and omit suggestions from the center's entry badges. No standing operator access. Apply school retention and approved support rules from 001.
- **FR-008** Use Arabic-first RTL reading and focus order, school styles, local dates and digits, isolated mixed text and written status labels. Support narrow phones, keyboard use and enlarged text. Include fictional open and answered examples in the demo and verify with a differently configured second school.

### Key Entities

- **Suggestion** belongs to one school and references the author and submitting role so directors can attribute it and return a decision privately. Keep only the proposal and submission time alongside those references. No new contact, pupil or class fields.
- **Review event** records the acting director, time, state, explanation and correction reason when applicable for accountability. Author read state distinguishes unseen answers.
- **Participation policy** records which additional roles can send at this school and the history of those choices.

## Success Criteria

### Measurable Outcomes

- **SC-001** At least four of five teachers independently submit a supplied short idea within one minute on a phone. All five correctly identify who can see their name before sending.
- **SC-002** With ten open ideas, a director can find the oldest and record a reasoned decision within 90 seconds. At least four of five authors can find the answer within 20 seconds and explain the next step.
- **SC-003** Twenty interrupted submissions retried after reconnecting yield exactly twenty entries. Across two schools and all three clients, every excluded role and expired relationship reveals zero entries or counts.
- **SC-004** Arabic-speaking school reviewers approve privacy, status and recovery copy. All three journeys work at 320 pixels wide without horizontal scrolling.

## Assumptions

Teachers and director decisions form the pilot. Optional audiences can follow independently. Signed submissions allow a private answer and attribution. Anonymous reporting, urgent incidents, public voting, discussion threads and attachments are outside this design. Generic push alerts follow 037. No response deadline is promised. Access relies on 001–004, demo examples on 010, and presentation on 012 and 017. The prototype illustrates P1 with a fixed school and sample dates. It does not enforce permissions or persist data.
