# 053 · Operator access: mockup notes

Round 2 (2026-12-26). Founder, round 1: school-approved support access is removed, only operators
decide, the school keeps being told; the first mockup did not look like the real app.

Screens are captures of the running app (local demo school and fixtures, fictional data) with the
proposed pieces injected, using the product's own stylesheets. Screens 2 and 3 of the Android row
sit on the Play Store captures; the Android school list is drawn. iPhone is not drawn: same layout.

- Founder, round 3: the console takes the director app's layout (sidebar, content area, same
  spacing). Spec 053 FR-021. It keeps the ink colour of screens outside a school (DESIGN.md).

- Founder, round 4: no limits for now (no maximum duration; exports, prints, salary and pay).

## Entry points
- Web: manbitna.com/ops/ → school → open access → person → the school's own address.
- Apps: sign in with the operator's email → school with an open access → person.
- "Switch person" and "end access" sit in the support bar on every screen.

## Decided
- Founder, round 1: no school approval. Notices to managers, audit trail and their end button stay.

## Open questions (with recommended answer)
1. Console and school addresses have separate sessions (014). How does entering sign you in there?
   Recommended: a single-use link valid for seconds, no second code.
2. Apps too, or web first? Recommended: both, as the spec asks; it is the larger share of the work.
3. Keep the plain "Manbitna support" entry beside impersonation? Recommended: yes.

## For the spec
Demo seed: past accesses. Android and iPhone parity: school list, person picker, support bar.
Access tests: ended access, read access refusing writes, other school.
