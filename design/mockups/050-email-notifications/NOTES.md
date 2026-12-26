# 050 · Email + push for every notification

## Ask (founder)
People can enable both email and push on all notifications we send.

## Screens drawn
1. Preferences: per category, a push switch and an email switch. Web, Android, iPhone, narrow web.
2. Every notification (39 role rows) as Android, iPhone, web push and the new email.

Entry points: account page «التنبيهات» card, `/inbox/preferences`, and the link in each email footer.

## Already in the product
Push for all of these; per-category push switches; one opt-in email fallback for notices
(`email/inbox.html`, subject = school name). Push wording is copied from `locales/ar.ftl`.
New strings: one line per event, detail labels, button «فتح في منبتنا», footer reason line.

## Decided, founder, round 1
Push texts must say why the push is there (almost all were identical). Emails do the same with more detail.

## Decided, founder, round 2: wording rule (keep as drawn)
- Push: what happened, child's first name, date/time, notice or activity title, teacher name.
- Email: the same line as subject, plus a details table (full name, group, room, times).
- Never in either: reason of a presence request, behaviour note text or kind, message or post body, marks, money.
- This reverses 037 FR-005 and FR-017 to FR-019: names become visible on the lock screen.

## Decided, founder, 2026-12-25: mockup approved, every recommended answer below accepted
1. Email when the person also has an active device? Yes: the switch means email, not fallback.
2. Email default? Off for every category, mandatory ones included. (The mockup shows urgent and essential switched on as an example.)
3. Can mandatory categories be turned off by email? Yes: only push stays locked.
4. Child-specific items by email (reverses 005 FR-034)? Yes, per the ask, with neutral text only.
5. Subject line = the push line (round 2 replaces «المدرسة · الفئة»).
6. Note text, reason or message body in the email? No: it would pass through the email provider and sit in inboxes.
7. Grouped events (progress, suggestions)? One email per 15 minutes, as for push.
8. Volume: Resend free plan is 100 emails a day, 20 kept for sign-in codes, shared by all schools.
   Recommended: move to a paid plan before release; skipped emails are otherwise silent.
9. Arabic wording review by an Arabic-speaking school user (037 SC-005).

## For the spec
Amend 005 (FR-026, FR-034) and 037. Demo mailbox email entries for every event, demo seed preferences,
Android + iPhone parity, MCP parity, unsubscribe link, access tests (re-check at send time).

## Decided, founder, 2026-12-25: titles
Optional title on notices, suggestions and private threads (they have none today).

## Decided, founder, 2026-12-25: the 30 other-version lines are approved

## Decided, founder, 2026-12-25: untitled, gender and count lines approved
