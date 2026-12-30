# Feature Specification: Reliable school workflows

**Created**: 2026-12-04 · **Scope**: the 41 numbered school usability findings, reviewed on
`08eeee0`. Existing feature rules still apply. In particular, 014 school addresses must continue
to work. The requirement numbers below deliberately match the original audit IDs.

## User Scenarios & Testing

1. **US1, P1: Finish a register with confidence.** A teacher marks a pupil offline, submits too
   early, reconnects, and finishes the register. After reopening, every mark has reached the
   school once; counts match the roster. A later correction names its pupil and preserves history.
2. **US2, P1: Use a shared Android phone.** A teacher resumes eligible cached work after an
   outage or restart. A second user on the device cannot see it. A family can select the right
   child and understand their week, even with large text or a different device language.
3. **US3, P1: Complete the school day.** From Home, a teacher reports absence, staff decide
   cover and log calls, and a guardian reads and acknowledges a notice without registering its
   opening manually. Daily tasks are reachable without knowing an address.
4. **US4, P2: Read and operate the interface.** On phone, tablet and desktop, both overlapping
   classes can be identified; keyboard users land in page content and staff can find actions.
5. **US5, P2: Recover and administer without guessing.** A school user can resend a code,
   distinguish failed from uncertain saves, manage appropriate settings and understand which
   records and features are actually available.

### Edge cases and access

Recheck tenant, current role, verified relationship and grant on every server operation. An
expired cover, withdrawn guardianship, sibling with another payer, and another school do not
give access. Never silently replay an ambiguous non-idempotent write. Sign-out, account change
and ended membership must not transfer offline pupil data to another person. An unreleased
mark is not a family-facing fact. Corrections and contact outcomes preserve the event history.

## Requirements

| Requirement | Observable behavior |
|---|---|
| FR-001 | A submitted register keeps the school’s counts when reopened, including when there are no editing controls. |
| FR-002 | A failed enhanced form save retains input and explains whether it was rejected or could not be confirmed, with a safe recovery action. |
| FR-003 | Today and Sessions work from all six office attendance pages; the teacher coordinator retains the correct role-specific navigation. |
| FR-004 | Web and Android distinguish a child with no scheduled class today from a class with no published mark, including weekend programmes and closures. |
| FR-005 | Timetables use the available content width, retain all seven days and allow each overlapping lesson’s group, time and room to be read and selected. Use a count and accessible selection when overlaps cannot fit. |
| FR-006 | People directory identity, deciding fields and Edit remain accessible in the area left by the tablet rail. |
| FR-007 | Labels for office and inbox destinations can be discovered on narrow screens without guessing that they scroll sideways. *(Amended by 046 FR-007: section tabs stay on one line, the rest under «المزيد».)* |
| FR-008 | Resend requests a code on the code-entry screen; neutral feedback, cooldown and rate limits do not reveal account existence. |
| FR-009 | Teacher and office home links have descriptive names and phone touch areas of at least 44 by 44 CSS pixels. |
| FR-010 | Skip to content moves keyboard focus beyond navigation to the current page; standalone pages retain a main landmark. |
| FR-011 | Identity/contact settings precede appearance, saves name their scope (one save since FR-042), and preview buttons are examples rather than active controls. |
| FR-012 | Finance introductions match actual authorized directory access; unavailable fee/pay functionality must not read like a zero balance. |
| FR-013 | Teachers reach a visibly labelled Report my absence from Home and their past absences from their schedule. |
| FR-014 | Error recovery returns a signed-in user to their authorized home/chooser; signed-out visitors get sign-in. |
| FR-015 | Links to people and school settings respect their destination permissions, without removing server-side refusals. |
| FR-016 | Sessions have recognizable, localized device labels, an identifiable current session and an unambiguous last-use time. |
| FR-017 | Account banner dismissal and sign-out-all confirmation work with and without native dialog invoker support. |
| FR-018 | The default Arabic group term is consistent in navigation, creation, assignment and attendance. Preserve school-defined names. |
| FR-019 | Roster import accepts a supported Excel sheet as-is, offers troubleshooting when needed and offers samples rather than a misleading chooser in sample-only mode. |
| FR-020 | Granted support visitors can tell when a people list is partial and can reach later authorized rows. Grant expiry still stops the next read. |
| FR-021 | In the standalone tour, View receipt stays next to the payment on phones without requiring sideways scrolling. |
| FR-022 | Archiving a campus requires confirmation naming the campus and a reason, records actor/time/reason, and preserves historical records. |
| FR-023 | At 200% text a guardian can identify both children and a teacher can identify all phone tabs; no action is obscured. |
| FR-024 | Local marks, school-received drafts and school-accepted final registers are distinct. Only a confirmed final submission switches to read-only. |
| FR-025 | An incomplete offline submit must not drop pending marks. Retries after uncertain delivery are idempotent. Named missing pupils, expired sign-in, a concurrently submitted register and a lost connection have distinct recovery paths. |
| FR-026 | Actual display records opening independently of acknowledgement across entry points and clients. One explicit acknowledgement may also record a missing opening; prefetch, previews and revisits do not create false receipts. |
| FR-027 | Call and cover choices open at the action, not below the listing. Cancellation is deliberate and identifies the class/time; cover options do not imply that substitution is the only choice. |
| FR-028 | A dial and its explicitly chosen outcome represent one contact attempt for the correct guardian; do not assume the call connected. Relationships/numbers use the same presentation as the student record. |
| FR-029 | Confirming an absence refreshes the status and available actions; a refusal explains what happened on the detail page. |
| FR-030 | Android distinguishes outages/timeouts from expired sign-in and denied roles. Previously authorized, eligible offline work is available on restart; with no usable cache, offer retry. |
| FR-031 | Android caches and merges eligible marks by account, school, membership and register; retries survive restart and respect the existing 72-hour, sign-out and revoked-membership rules. |
| FR-032 | Existing student/family, staff/group/timetable and attendance/cover screens are reachable in the correct Android role. Never expose a screen to an unauthorized role merely to make it reachable. |
| FR-033 | Android uses the seven-day timetable with a time axis and a phone day switcher. Family attendance scrolls, uses localized states/dates and distinguishes loading, empty and unavailable. |
| FR-034 | At supported large text sizes, including 200% where supported, Android users can reach account, sign-in and register actions around the keyboard. |
| FR-035 | Child selection and affected greetings preserve compound Arabic names; the selected child is distinguishable on the destination. |
| FR-036 | On both clients, corrections show the pupil and old mark and require an explicit replacement and reason; errors and success appear in context. |
| FR-037 | Android strings and reading direction follow one effective language; school digits and mixed-direction values remain correct. |
| FR-038 | Android Back returns to the preceding screen. Rotation and recreation restore the authorized destination and safe draft state; marks survive independently of the visible screen. |
| FR-039 | Home sessions show group, time and room, never serialized objects; unrecognized responses and transport errors produce localized feedback, not raw diagnostic text. |
| FR-040 | Message the school opens a private enquiry for the selected child. Offer dialling only with an authorized school contact and provide notification settings after permission denial. |
| FR-041 | Admin date/region/time-zone entry uses appropriate controls and save feedback near the action. Absences retain both start and end times. |
| FR-042 | *(added 2026-12-29)* A page with more than one save never discards what was typed in another part of the page. A refused save keeps every typed value and marks the refused field. A confirmation is visible from the button that caused it. School settings has one save for the details and the colours, at the end of the page; the logo is sent on its own without reloading the rest. |
| FR-043 | *(added 2026-12-29)* Granting a permission offers only the people and permissions to which it can apply (057 FR-016), and changing the person keeps a chosen permission that still applies. The account page shows session times in the school's time zone and digits, and breaks no word at 320 px. |

## Success Criteria

- **SC-001**: In an incomplete offline submission, after reconnect, completion and reload, zero
  acknowledged marks are lost or duplicated; read-only counts match all recorded pupil rows.
- **SC-002**: Each audited home/menu journey can be completed by ordinary navigation, for
  eligible roles only, in both fixture schools. Users do not need a developer-supplied link.
- **SC-003**: At 390, 600, 768, 1024 and 1280 px both simultaneous classes remain selectable.
  At 200% text users can distinguish both children and reach the primary action.
- **SC-004**: A genuinely read notice is opened but not acknowledged until one explicit tap.
  A prefetched notice is neither. A dial and outcome count once.
- **SC-005**: Arabic-speaking staff validate new wording and first-use journeys; actual Android
  restart/airplane-mode, Back, large text and keyboard checks are distinguished from host tests.

## Assumptions

No new finance ledger, contact visibility, device fingerprint or infrastructure. Reuse the
existing catalog’s directory term `المجموعات` pending pilot terminology feedback. Enforce
012/013 school branding rather than introducing a third visual style.
