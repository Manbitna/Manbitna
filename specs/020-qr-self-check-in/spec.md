# Feature Specification: Student cards for QR attendance

**Feature** `020-qr-self-check-in` · **Amended** 2026-12-15

## User scenarios and testing

### US1 · Print student cards (P1)

A director or administrator opens the student directory, filters it and prints student cards. Each
card fits a business-card holder and shows the school, student name, student number and a reusable
attendance QR. An enrolled student can have a card without an app account. Reprinting the same
student gives a usable copy of the card.

**Independent test** Print a batch containing a student without an account. Check that the cards
match the filtered directory and that the school audit records the requester and time. A teacher,
finance officer, guardian or student role cannot open the card print action.

**Print format test** Print at actual size, trim a card to its boundary, and measure it. Check that
the school and student details are legible, including a long student name, and scan the trimmed QR.

### US2 · Take attendance by scanning cards (P1)

The current teacher of record (including current cover), director or administrator opens a register
and scans a pupil's card from the Android or iPhone register. The chosen register determines which
attendance is taken, in both daily and per-session modes. A successful scan fills a blank mark with
Present and shows the pupil and result. The operator can scan the next card or keep marking manually.

**Independent test** Scan an enrolled pupil's card against an open register, then rescan it and scan
one for a pupil outside the roster. Verify the accepted mark, duplicate feedback and refusal. Repeat
with a second school, an unrelated teacher, expired cover, a withdrawn enrollment, a cancelled
session and a submitted register. Confirm existing marks survive all scans.

### US3 · Review attendance and notify guardians (P2)

Scans feed the draft register. Staff can review marks and submit through the existing rules. A
flagged linked guardian receives the configured arrival alert when the scan is accepted.

**Independent test** Set a manual mark and scan that pupil's card. It remains unchanged. Scan an
unmarked pupil, verify one arrival alert for their flagged guardian, manually change the mark, and
submit. Check the original scan remains attributable and the demo alert is confined to the mailbox.

### US4 · Show my attendance card (P1)

A signed-in pupil who forgets their printed card can open **My attendance card** directly from
their Android or iPhone home and show the QR to a teacher or office staff member.

**Independent test** Open the card as a pupil and scan it from an authorized operator's register.
Check that it identifies the same pupil as the printed card, that no attendance changes when the
pupil opens the card, and that no other role or school context can open it.

## Functional requirements

> **Extended by [027](../027-office-redesign/spec.md).** FR-001 (who may scan: delegated staff holding the `card_scanning` grant, and an entrance mode that resolves the register automatically), FR-005 (roster check: an entrance scan resolves the pupil's eligible register instead of a selected one) and FR-017 (scanning also ships on the web with a camera) are extended by 027 FR-014–FR-023. The rest of this specification is unchanged.

- **FR-001** The camera action belongs to the selected, writable register. The current teacher of
  record, director or administrator can scan. Access is checked again when the scan is recorded.
- **FR-002** A reusable code identifies one student in one school. It carries no readable name,
  student number, group or session details. The operator checks the physical card against the pupil.
- **FR-004** Card scanning is on by default and can be disabled per school.
- **FR-004a** Directors and administrators can print bounded batches of cards for enrolled pupils
  from the student directory. Print preparation is audited and the response is private.
- **FR-004b** A finished student card MUST measure **85 × 55 mm** in landscape orientation when
  printed at actual size and trimmed. The school name, student name and number, and QR code MUST fit
  inside the trim boundary. The QR code MUST scan after trimming.
- **FR-004c** Student cards use the single top-band design showing the school name, Manbitna mark, student name, number, date of birth, optional portrait and attendance QR. Cards ignore the school's palette setting: boys' cards use the green (`sidr`) palette and girls' cards use the pomegranate (`rumman`) palette. Honour school digit preferences. Missing portraits leave the remaining content readable.
- **FR-005** A scan accepts only an enrolled student on the selected register's roster on its date.
  Old session codes are rejected. Students have no scanner or scan authorization. Session QR display
  and printing are removed for every role.
- **FR-006** A scan fills only an unmarked pupil as Present, attributed to the operator. Duplicate
  requests and repeated scans do not overwrite marks or send another arrival.
- **FR-007** Scans are accepted in the register's school-time scan window, until session close or
  submission. A daily register uses its anchor and can accept scans until its daily cutoff if that
  is later than the anchor session's end. Cancelled or withdrawn sessions cannot accept scans. Amended 2026-12-16 (028 FR-012): a scan made
  inside an explicitly selected register is also accepted after that window while the operator may
  still mark the register by hand. Amended 2026-12-18: every scan, entrance or in a selected register,
  is also accepted for 24 hours after that window closes, until submission. After the 24 hours a
  selected-register scan keeps the hand-marking rule above; an entrance scan is refused.
- **FR-008** Authorized scan attempts retain the actor, target register or session, time and outcome
  under the existing retention policy. Unknown cards are logged without attributing them to a pupil.
- **FR-009** The operator receives localized feedback on each result. A refused card reveals no
  pupil outside the selected roster.
- **FR-010** Card scans require a connection for immediate authorization and feedback. Manual register
  marking retains its existing offline support.
- **FR-011** Register readers can identify scanned marks. Staff can edit a draft or make an audited
  correction under 004. Earlier scan records and historical self check-ins remain readable.
- **FR-012** A scan does not submit a register. The existing absence and release rules still apply.
- **FR-013** The register and scan history retain who marked attendance and when.
- **FR-014** The existing arrival setting sends an inbox alert and optional push only to currently
  linked, flagged guardians when a scan is accepted, regardless of release policy. Amended 2026-12-16
  (028 FR-013): no alert for a scan accepted more than 30 minutes after the scan window closed.
- **FR-015** Lock-screen alerts keep the existing discreet wording.
- **FR-016** The demo uses its local mailbox for arrival alerts.
- **FR-017** Scanning ships on Android and iPhone. The office prints from the web student directory.
- **FR-018** Fictional demo pupils and registers support the card workflow.
- **FR-019** Copy is Arabic first and localized, with RTL and isolated names and numbers.
- **FR-020** The student home MUST offer quick access to the signed-in, currently enrolled pupil's
  own digital attendance card when school card scanning is available. The card displays the
  school, the student's name and the same reusable QR as the printed card. The app fetches the
  card on demand with a connection. Displaying it cannot record attendance (FR-001, FR-005).

## Key entities

- A student card carries a signed attendance identifier for an existing student record.
- A scan attempt records the authenticated operator, target session, result and resolved pupil if any.
- A draft attendance mark records Present with the scan as its source.

## Success criteria

- **SC-001** A teacher can scan 20 pupils' cards from one open register within three minutes.
- **SC-002** All agreed negative cases reject scans without changing attendance or sending alerts.
- **SC-003** Repeated scans and retries create at most one arrival alert per first accepted mark.
- **SC-004** A director can prepare a printable batch of cards within one minute.
- **SC-005** In the print acceptance test, trimmed cards fit an 85 × 55 mm business-card holder and
  every test card scans from the printed version.

## Assumptions

Office staff means director and administrator. Cards are school-issued identifiers, so pupils
without accounts participate. Physical card handling and replacement remain with the school.

## Follow-up scope

Feature 024 supplies private student portraits for the printed cards.

> **Extended by 027** (delegated staff with a `card_scanning` grant, automatic register resolution at the entrance, web cameras): FR-001, FR-005 and FR-017 above still govern the scoped scan; the entrance mode is specified in `specs/027-office-redesign`.

## Amendment (2026-12-23): server PDFs

Since [feature 045](../045-printable-documents/spec.md) student cards are printed from a PDF the server builds, not from
a web page. Where this spec describes a printable web page or HTML document, 045 applies.
