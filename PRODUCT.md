# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

Manbitna has one identity (the Waha and Daftar styles, the school palettes, the mark) on every client: server-rendered web pages, a native Android app (Kotlin, Jetpack Compose) and a native iPhone app (Swift, SwiftUI). The apps do not take on the Material or iOS look. They do keep the platform behaviour people expect: back gestures and navigation, share sheets, notifications, the phone dialler, system text size and accessibility settings. Android and iPhone cover the same screens (017 FR-003).

## Users

Every school role is a primary user. Design decisions weigh all of them, each on the device they actually use:

- Director (مدير المدرسة): opens the day on what needs a decision: groups meeting today, sessions without a teacher, missing registers, financial items.
- Administrator (مسؤول الإدارة): runs enrolment, the timetable, the cover desk, invitations and the office inbox, mostly at a desk.
- Teacher (المعلّم): takes the register, reports an absence, covers a session and writes to assigned classes, on a phone, often one-handed, sometimes offline.
- Finance officer (مسؤول المالية): records payments, issues receipts, follows teacher pay and closes the month.
- Guardian (وليّ الأمر): reads notices for each linked child, acknowledges, replies privately and, when they are the payer, opens statements and receipts, on a phone.
- Student (الطالب): sees today's classes, class notices and their own published attendance.

The platform operator console serves the people running Manbitna itself and uses the master brand. It is not a school role.

## Product Purpose

Manbitna is the operations and communication system for independent, full-time, in-person Islamic schools. The office runs the timetable, registers and cover. Families receive school and class news in Arabic and can reply privately. Finance keeps tuition and teacher pay as separate ledgers.

Manbitna is a charity project. Schools do not pay for it, and there is no sales funnel, subscription or pricing. The founding school in Algeria is the design partner. Other independent schools can be onboarded free of charge, each as its own tenant with its own identity, calendar, fees and vocabulary.

Success for the pilot is the scorecard in `docs/Manbitna-Product-Spec.md`: teachers submit registers on a phone without founder help, every affected class gets cover or a recorded decision, a parent opens a notice from a push and acknowledges it, balances reconcile, and there are zero cross-school or unrelated-child disclosures.

## Positioning

Manbitna is built around one Islamic school's actual operating day, in Arabic first, and given away. Existing tools (Masira, Nezam) already offer Islamic-school operations, Arabic RTL, attendance and family apps, so feature lists do not set Manbitna apart. Ease of use on that school day, entirely in Arabic, for every role, is the claim to prove with directors. The demo school exists so a director can try it before deciding to adopt it.

## Operating Context

- A school day: a teacher reports an absence before lessons, the office finds cover, a substitute marks attendance on a phone, a class teacher posts a room change, a guardian acknowledges from a push and asks a question, a sibling's cash payment produces a receipt, and finance closes the month.
- Teachers and families use low-to-mid-range Android phones over slow or intermittent connections. Registers work offline and sync later.
- The office desk (enrolment, timetable, finance) is used on a desktop or laptop, but every screen must still work on a phone.
- Receipts are printed from the browser and handed over at the desk. Digit style and date display are school preferences and apply on paper too.
- The office can always phone a registered guardian. Push speeds things up but is never the only channel; the inbox always holds the notice.
- Algeria, Algerian dinars (DA, دج) and the Algerian weekend are the first school's configuration, not product constants.

## Capabilities and Constraints

- Features are specified in `specs/` (001 to 018) through Spec Kit. The constitution in `.specify/memory/constitution.md` governs every change.
- Arabic first and right to left on every screen, notification, receipt, export and error. French and English are translations. No user-facing string is hard-coded; one Fluent catalog serves web, Android and iPhone.
- Phone numbers, IDs, amounts and mixed-script names stay legible in their natural direction inside RTL text. Arabic search matches with or without diacritics and across common letter variants.
- One school is one tenant. Access comes only from verified relationships and explicit grants, re-checked at read time. Guardian numbers and salaries are separate permissions.
- History is never rewritten. Corrections are new records with actor, time and reason.
- Each school picks a named two-colour palette from a curated catalog of eight and one of two styles: Waha (default, warm and calm) or Daftar (crisp workspace). Schools never enter free colours, fonts or styles. School-facing surfaces carry the school's identity, with Manbitna as a small endorsement. Marketing and operator surfaces use the Manbitna master brand.
- Performance budget: at most 30 KB of compressed JavaScript per web page, except 220 KB total for the 052 voice call page after explicit start or join. Every page must be usable within 2 seconds on a low-end Android phone over a slow connection; native apps open to a usable home within 2 seconds and download under 15 MB.
- Everything runs on free tiers (Cloudflare Workers, Neon, a free email tier).
- Deferred until schools ask for them: online payments, statutory payroll, course content and Qur'an progress tracking, moderated class discussions, SMS, multi-campus reporting.

## Brand Commitments

- Name: منبتنا · Manbitna, "our place to grow". The root of مَنْبِت also appears in Qur'an 3:37. Domain: manbitna.com. Trademark clearance is open.
- The book-and-arch mark and its lockups are kept. Inside a school the icon takes that school's palette; outside any school it is uncoloured (ink).
- Typefaces are fixed per style (constitution VI): Waha uses Noto Kufi Arabic for headings and figures and IBM Plex Sans Arabic for text; Daftar uses IBM Plex Sans Arabic.
- Brand assets live in `brand/` (brand guide PDF, brand kit, colour studies, email headers, store assets). Design tokens and the palette catalog live in `design/tokens.json` and `design/catalog.json`. Approved mockups for the Waha and Daftar directions are in `design/mockups/012-redesign/`, and the 013 ergonomics mockups in `design/mockups/013-ui-ergonomics/`.

## Evidence on Hand

- The product brief (`docs/Manbitna-Product-Spec.md`), the Arabic director's brief (`docs/Manbitna-Director-Brief-AR.pdf`) and the clickable walkthrough (`docs/Manbitna-Walkthrough.html`).
- A fictional demo school that anyone can open, each visitor in their own copy (feature 010), with its demo mailbox.
- The founder's design reviews recorded in the 012 and 013 specs and mockup briefs.

Manbitna is pre-pilot. No real school data has been imported; Algerian Law 18-07 (as amended by Law 25-11) transfer authorisation must be settled first. There are no testimonials, usage figures, school logos, partner quotes or adoption numbers, and future work must not invent any. Screenshots, demos and tests use fictional data only.

## Product Principles

1. Design each screen for the role and device that will use it during the school day: the teacher's phone register first, the office's desk lists second, never one compromise for both.
2. Arabic is the design source. A screen is not done until it reads correctly right to left and has been checked by an Arabic-speaking school user.
3. Every school must feel like its own place. Its name, palette and vocabulary lead; Manbitna stays in the background.
4. Show what needs attention today before anything else, and make the next action one tap away.
5. Frugal by default: small pages, fast on cheap phones and slow networks, nothing that costs a school money.

## Accessibility & Inclusion

- Teacher and family journeys must work one-handed on a low-to-mid-range Android phone over a weak connection, including offline registers.
- Attendance states use fixed colours always paired with an icon and a word, never colour alone.
- Every palette and style combination is checked for contrast and Arabic rendering in light and dark mode.
- RTL reading and focus order on every screen; native apps honour system text size and screen readers.
- Some guardians have not installed the app or have turned notifications off. The office phone call and the inbox cover them.
