# Implementation Plan · Student cards for QR attendance

## Technical context and research

Reuse the audited student directory print flow (018), native camera components (020), register
authorization and session locking (004), and the existing arrival outbox. The signed, versioned card
payload identifies one student within the authenticated school. The signature is domain-separated
from legacy session QR keys using the configured attendance secret. Cards stay valid across
registers. Reprinting is deterministic, and the secret is kept stable to preserve issued cards.
A missing secret disables printing and scanning while leaving manual attendance usable.

Render QR modules with the small pure-Rust `qrcodegen` encoder to keep card rendering local and avoid
sending student identifiers to a vendor. Use smaller batches for card pages. The browser handles
printing so the school can access its printers. Native apps offer the same camera action on the
existing Register page, including office navigation. Scan requests are online so role and register
access can be checked at capture time. Manual attendance retains the existing offline flow.

For FR-004b, use a stylesheet loaded only on the student-card print view. Define the cut boundary
in millimetres and lay out up to eight 85 × 55 mm cards on A4, with a quiet zone around each QR.
Verify the box dimensions in print media and pagination at 100% scale.

For FR-020, add a student-only GET operation without a pupil ID in the path. Resolve the enrolled
pupil from the verified school and person on each request, check the school's card-scanning setting,
and reuse the signed QR encoder. Send its module grid and the display names in the private response
so both native homes can draw it without new dependencies. Keep it in memory only while displayed.

## Constitution check

Use shared Fluent copy and RTL print markup. Scope all reads to the active school, current role,
teacher of record and roster. Check authorization and open state under the register session lock.
Keep old scan history and mark sources. Add one migration for the card source and retirement of the
legacy student locking function. Reuse the demo and arrival mailbox. Verify the cross-school and
role negatives, retries, audited print and rendering. Staging CPU and physical camera checks require
their respective environments.

For FR-004c reuse the directory hit birth date, authenticated portrait URL, school palette tokens, and shared brand glyph. Offer two CSS print layouts with an accessible selector and carry the choice across batches. Preserve the existing QR encoder, authorization and audit flow. Verify two palettes, missing portraits, long names and actual-size print and scans.
