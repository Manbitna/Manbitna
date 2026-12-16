# Entrance scanner: build against mockup view 11

Pairs: `scan-desktop-{mockup,demo}.png` (1440 px) and `scan-phone-{mockup,demo}.png` (375 px). The "demo" shots are the real page with an unknown-card result shown.

Matches: header with date, time and تحديد الحصة تلقائيًا; connection tag; sound toggle; dark preview panel with dashed frame and ضع البطاقة داخل الإطار; result line directly under the frame, tinted by outcome; count tag and recent scans with group, operator, time and a link to the session; choose dialog (group, teacher, room, time) with dismiss; class scanner progress line.

Differences, on purpose:
- The mockup's employee selector, connectivity switch, sample card bank and "simulation only" captions are prototype-only (screens.md) and are not built.
- The back control is the shared icon button of the page header, not the labelled white button of the mockup.
- The preview panel uses the school's main colour (a dark green in the Sidr palette) instead of the mockup's fixed dark green.
- The start button sits in the panel because the browser asks for the camera only on a press (FR-017).
- Dates follow the school format (Gregorian and Hijri); digits come from the school digit formatter.

Not shown: the live camera, the class scanner page and the choose dialog at 375 px were checked in the browser, not captured here.
