# 045 Printable documents: mockup notes

Goal (founder, 2026-12-23): every printable page is a server-built PDF that looks the same everywhere.

## Drawn
Student directory (with continuation page), teacher directory, pupil progress report, guardian
collection list, student cards, tuition receipt, phone flow (web, iPhone, Android).
Employee directory uses the teacher directory layout.

## Already in the product
School name, logo, palette, fonts; the data behind each page; print audit rows.

## Open questions
1. Renderer. Recommended: Cloudflare Browser Run (headless Chromium) renders these HTML templates.
   Free plan: 10 browser minutes a day, 1 request per 10 s; Workers Paid lifts the limits.
   Other option: the Rust PDF writer of 006 research R22 (10 ms CPU gate, every layout drawn twice).
2. Letterhead colour: school palette (recommended) or black only.
3. Receipt: A4 with original and school copy (recommended), or one A5.
4. "Printed by" name and time in the footer. Recommended: yes.

## For the spec
Android and iPhone parity, demo data, access tests per document, amend 006 R22, 009 T079, 018, 020, 029, 038.

## Decided (founder, round 1, 2026-12-23)
- Mockups approved as drawn.
- Renderer (round 2): Cloudflare Browser Run (headless Chrome); pay when needed, measure usage. The Rust writer spike was dropped.
