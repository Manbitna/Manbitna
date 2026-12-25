# 049 · Account page (web)

## Why the page looks broken today
- `/account` extends `layouts/base.html`, not the school shell: no rail, a 680px column of loose text on a wide screen, and the sessions table below at a different width.
- The install card (023) sits first. The rail link lands on `#school-install`, which opens a disclosure inside a disclosure (three browsers) plus four paragraphs.
- It has a 4px side stripe in the school colour, heavier than the product's borders.

## Screens
1. Desktop: school shell, cards in two columns, sessions table full width.
2. Install: one button (Chrome, Edge); one line (Safari on Mac); hidden otherwise or when installed.
3. Narrow web: one column.

## Open questions (recommended answer)
1. Show the school rail on `/account` when on a school host? Yes. The generic host keeps today's chrome, with the cards.
2. Decided, founder, round 1: no install jargon, the button installs in one click. No dialog, no browser steps, no shared-computer or launch paragraphs. Safari line and hiding when no prompt are proposed, not yet confirmed.
3. Save button or apply on tap for language and theme? Keep Save, it works without JavaScript.

## For the spec
Web only. Android and iPhone account screens are not touched. No new data, so no seed, mailbox, push or access changes. Amend 023 FR-001 (account retry), FR-004 (guidance) and FR-006 (shared-computer sign-out text) and 001 FR-010 before building.

## Approved

Decided, founder, round 2: approved as mocked (school rail, cards, one button, Safari line).
