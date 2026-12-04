# Acceptance walkthrough

Use the native devserver against a throwaway PostgreSQL 17 database and its fictional schools;
use a distinct `MANBITNA_PORT` per run. Use the demo separately for its seven personas.

1. **Register:** open a writable school register, mark one pupil offline, immediately submit
   with pupils missing, reconnect and reload. Complete the rest and submit. Check the original
   pupil in the school's record, not just the phone. Repeat a lost response and a second-device
   submission. Reopen a submitted roster and compare counts. Correct one named pupil with reason.
2. **Android:** use the teacher, guardian, student and office entries from Home, not direct links.
   In airplane mode restart an eligible teacher register, then return online. Change account,
   membership and school; check isolation and expired cover. Try Back, rotation, keyboard and
   the largest font/display settings. Record whether each result is a unit/render or device check.
3. **Families/office:** run the Friday closure and Saturday programme; switch between compound
   sibling names, read a notice from home and explicitly acknowledge once. Verify staff contact
   outcomes count once, restrictions remain in force, and absence confirmation updates its screen.
4. **Layouts/account:** exercise every implicated office tab at 390/768/1280 px and keyboard
   skip; read overlapping lessons at 600/1024 px too. Try 200% font, RTL and LTR. Retry a failed
   contact save and a resend code. Archive a fictional campus only after a reason. Verify grant-only
   operator list paging and the standalone demo receipt on a narrow phone.
5. Run targeted Rust and Playwright suites, DB and Android regression checks, token verification/
   budgets and Fluent export parity. Retain the distinction between local results, CI and
   pilot-staff/hardware observations.
