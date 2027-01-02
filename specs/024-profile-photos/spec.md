# Feature Specification: School profile photos

**Feature Branch**: `codex/024-profile-photos`

**Created**: 2026-12-13

**Status**: Draft

**Input**: Optional student, teacher and staff photos on profiles and creation and invitation forms, with photos on student cards.

## User Scenarios & Testing

### User Story 1 - Recognise someone from their profile (Priority: P1)

An authorised school user can recognise a person from their portrait. The school office can manage the portrait from an existing editable profile.

**Why this priority**: A portrait helps distinguish people with similar names.

**Independent Test**: Add, replace and remove photos on existing student, teacher and staff records.

**Acceptance Scenarios**:

1. **Given** a person has a portrait, **when** an authorised user opens their profile, **then** the portrait appears beside the name. A profile without a portrait shows the person's initial.
2. **Given** a verified guardian or assigned teacher can open one student's profile, **when** the relationship or assignment ends, **then** a previously copied image URL also loses access.
3. **Given** an invalid image or a storage outage, **when** the office changes a portrait, **then** the previous portrait remains and the office sees translated guidance.

### User Story 2 - Add a portrait while creating or inviting a person (Priority: P1)

The school office can select a photo when enrolling a student, creating a teacher or staff record, or inviting an eligible person.

**Why this priority**: The office can capture a portrait while entering the person's other details.

**Independent Test**: Submit each form with and without a portrait and inspect the resulting profile.

**Acceptance Scenarios**:

1. **Given** a valid enrolment or staff creation form with a portrait, **when** it succeeds, **then** the portrait appears on the resulting profile.
2. **Given** an eligible school invitation with a portrait, **when** the invite is accepted, **then** the person's profile shows it. Invitation messages and unauthenticated screens contain no portrait.
3. **Given** a skipped photo field, **when** the form is submitted, **then** the existing workflow finishes without extra steps and any existing photo is preserved.

### User Story 3 - Recognise the pupil on a student card (Priority: P2)

The office can print attendance cards with portraits, and a pupil can show their portrait on their own card.

**Why this priority**: The photo helps match the card to the pupil who presents it.

**Independent Test**: Print a mixed batch and open a pupil's own card, then scan cards with and without portraits.

**Acceptance Scenarios**:

1. **Given** a pupil with a portrait, **when** their attendance card is printed or displayed, **then** the portrait appears alongside the name, school number and code.
2. **Given** no portrait or a failed image load, **when** the card is displayed, **then** the name and number remain readable and the code still scans.

### Edge Cases

- A person with several memberships or staff stints within one school has one current portrait.
- A failed upload or failed form submission cannot set a portrait or send an extra invitation.
- A replaced or removed portrait is unavailable via its previous URL. A previously printed card retains the photo printed on it.

## Requirements

### Functional Requirements

- **FR-001**: Student, teacher and staff profiles and the corresponding school account profiles MUST show the current optional portrait or the person's initial.
- **FR-002**: Enrolment, staff creation and school invitation forms MUST accept an optional portrait for the resulting eligible person. Invitation emails and unauthenticated invitation flows MUST omit it.
- **FR-003**: The school office MUST be able to add, replace or remove a portrait wherever it already has authority to edit the corresponding record. Role managers MAY set a portrait while making an eligible invitation. Omitting the photo field MUST preserve any existing portrait.
- **FR-004**: Each photo read MUST verify current school membership, role and relationship under the corresponding profile rules. A guardian's link to a pupil must be verified by the office for photo access. Inaccessible photos MUST reveal no image data, including after assignment expiry or a school switch.
- **FR-005**: The system MUST accept still portraits within documented bounds, strip image metadata, give translated guidance for failed uploads and preserve the current portrait on failure.
- **FR-006**: Office print batches and a pupil's own attendance card MUST show the current portrait when available while preserving the card dimensions, identity details and scan rules.
- **FR-007**: Portrait data MUST belong to one school, remain private and follow the school's agreed retention and exit process. Successful adds, replacements and removals MUST append actor, timestamp and reason to the portrait history.
- **FR-008**: Web, Android and iPhone MUST offer equivalent school profile and form behaviour where those flows exist. Copy MUST be localised and controls MUST work in Arabic RTL.
- **FR-009**: The demo MUST include fictional portraits and unpictured people.
- **FR-010** (added 2026-12-24): In the Android and iPhone apps the portrait itself MUST be the control that adds, changes or removes a photo, with a camera mark and an accessible name. No separate button opens the photo picker. When there is a photo, tapping it MUST offer changing or removing it. Saving a newly picked photo stays an explicit action.
- **FR-011** (added 2027-01-02): Wherever a user can add or change a person's portrait on web, Android, and iPhone (existing profiles, enrolment, staff creation, and school invitations), the control MUST offer taking a photo with the device camera alongside choosing an existing image from the device library or files. On phones (Android, iPhone, and mobile web), taking a photo MUST open the camera directly with minimal steps; on desktop web, it MUST use the browser camera when available. When a device has no camera, the camera option MUST be omitted without affecting library or file selection. When camera permission is denied or the camera cannot open, the user MUST see translated guidance and remain able to choose an existing image. Photos captured from the camera MUST follow the same client-side orientation, resizing (max 384×384 JPEG, 96 KiB), metadata stripping, preview, explicit save on existing profiles (FR-010), and access/audit rules as chosen photos. No new notifications and no new personal-data fields are added.

### Key Entities

- **School portrait**. Optional image identifying one person within one school. It lets authorised users recognise that person by sight on profiles and attendance cards.
- **Portrait change**. Append-only history of who set, replaced or removed a portrait, when, and for what reason.

## Success Criteria

### Measurable Outcomes

- **SC-001**: All three covered creation and invitation flows succeed with and without a portrait and display the expected result.
- **SC-002**: Zero portrait disclosures in unauthenticated, unrelated, expired cover, payer-only, wrong-role and second-school test cases.
- **SC-003**: An eight-card print batch containing two or more portraits fits the existing card dimensions and every QR code scans. A pupil's own card scans with or without a portrait.
- **SC-004**: Every successful change has one attributable history record. Failed changes leave the prior photo and history intact.

## Assumptions

- Guardian-only profiles, operator provisioning, bulk imports and general directory exports are outside the feature.
- Existing role and relationship rules govern viewing and editing. Self-service portrait editing requires existing record-edit authority.
- Feature 020 supplies the printed and on-screen attendance cards. Feature 024 updates the photo scope described in 002 and the avatar behaviour described in 009.
