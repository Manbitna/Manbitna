# 068 · Paper sheets page (mockup notes)

Web only redesign of `/{role}/office/sheets` and its check-in page (feature 061).

## Screens
Sheets list (default), print dialog, teachers tab, check-in, empty state, narrow web, dark.

## Entry points
Menu «المتابعة الورقية» (unchanged). Teacher page keeps its own small print dialog.

## What the product already gives
- Phone apps already use views with counts, search, header actions and a print sheet. No phone change.
- Print, check-in, work mode and choices endpoints exist. The list component (046) gives search and rows.

## New for the spec (061 amendment)
- Web list views with counts and a «النوع» column.
- Page count in the print dialog before printing (FR-008 asks for it; the web form does not show it today).
- Filters by teacher and kind (FR-005).
- No new data, no new sender: demo seed, mailbox port, push, MCP and access rules unchanged.

## Open questions (recommended answer drawn)
1. Keep «من يعمل على الورق» on this page? **Yes, as a second tab**: the office sets several at once.
2. Where do «عبارات نهاية الفصل» go? **A gear in the header**, as on the phones; used once a term. The page itself is not redrawn.
3. Should the page count be live as boxes are ticked? **Yes**, if it fits the 10 ms budget; otherwise one total on a confirm step.
4. Sheet entry screens (`/sheets/{id}`) in scope? **No**, a separate pass if they need it.

## Decided
- Founder, round 1: the layout is good. The print dialog picks the week with the timetable's selector
  (previous, this week, next), with no limit on past weeks. The same control replaces the date field in
  the teacher page's print dialog.
- Founder, round 2: check-in actions live in the header; progress is shown in the header, not in a card.
- Founder, round 3: no number field in the header. The scan identifies the sheet; typing the number is a fallback (torn code) behind a pencil button, and hand-scanner input is caught page-wide.
- Founder, round 4 (2027-01-01): approved. The recommended answers to the open questions stand.
