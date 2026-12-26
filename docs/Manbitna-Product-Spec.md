# Manbitna · منبتنا
## An operating day at an Islamic school

**Product brief for the founding school · 30 November 2026**

> **Amended 2026-12-09.** Manbitna is a charity project (constitution 1.8.0). Schools never pay, and other independent schools are onboarded free. Where this brief mentions buyers, sales, pricing or subscriptions, read "a school considering Manbitna" instead; the specs in `specs/` are the source of truth.

Manbitna is the operations and communications system for a full-time, in-person private Islamic school in Algeria. The office runs the timetable and registers. Families download the parent app and receive school and class news in Arabic. A director opening the Arabic home screen should see which groups meet today, which sessions still need a teacher, which registers are missing and which financial items need a decision.

### The name and address

**منبتنا · Manbitna** means “our place to grow.” The root of مَنْبِت also appears in the description of Maryam’s upbringing in Qur’an 3:37. The founder acquired **manbitna.com**. School workspace URLs shown in examples are illustrative. Trademark clearance remains open. [Birzeit lexicon](https://sina.birzeit.edu/qabas/lemma/2022173800) · [Qur’an 3:37](https://quran.com/3/37)

### The first customer

Your father’s school is the design partner. The pilot uses Algerian dinars (DA, دج) for fees, receipts and teacher pay. Start with the director, the person who maintains the register, one teacher, the person who handles money, and a small group of families. The next buyer is a director at an independently run school with similar day-to-day work. Treat its separate ownership, calendar, school identity and local vocabulary as normal from the start.

### The day the pilot should handle

1. **Before lessons.** A teacher reports that she will miss two sessions. The office sees both affected groups, finds a free substitute for one, and keeps the other visible until someone decides how to cover it.
2. **During the session.** The substitute opens the correct roster on a phone and marks attendance. The regular teacher’s future timetable stays intact.
3. **During the afternoon.** The class teacher posts a room change to two groups. A guardian taps a push notification, acknowledges the notice and asks a question privately. At the desk, a sibling’s cash payment produces a receipt and updates the family statement.
4. **At month-end.** Finance reconciles receipts and checks pay due. An approved cover allowance appears on the substitute’s record. Teacher pay follows the staff agreement. It stays the same if a family misses a tuition payment.

### What a buyer should be able to see in a demo

Give a second director their own school-branded sample workspace. Let them change a class, take attendance and find the resulting family record, entirely in Arabic. Masira already advertises Islamic-school operations and Arabic RTL, and Nezam already offers attendance, payments and a bilingual family app. Ease of use on this particular school day is a proposition to prove with directors. [Masira](https://masira.aharsg.com/) · [Nezam](https://nezam.fr/en/)

---

## What each person sees after sign-in

Each invitation belongs to a school and a verified person. The header shows the current school and role. A person with several roles or school memberships explicitly switches context. Removing a role or ending an assignment removes its associated access.

| Role | First screen and actions | Access boundary |
|---|---|---|
| Director · مدير المدرسة | Today’s groups, uncovered sessions, outstanding registers, school-wide notices and authorised balances. Approve or delegate decisions. | School-wide operations. Salary visibility requires an explicit grant. |
| Administrator · مسؤول الإدارة | Enrolment queue, timetable and cover desk. Maintain records, invite users, send announcements to staff and families, and manage the office inbox. | Operational records. Financial duties can be granted separately. |
| Teacher · المعلّم | Next class, room, roster and attendance action. Report an absence, open a cover session and message assigned classes or their guardians. | Assigned students and sessions. Cover access ends with the assignment and correction window. |
| Student · الطالب | Today’s classes, class notices, schedule changes and own published attendance. | Own record. A school can invite older pupils and use guardian access for younger ones. |
| Guardian · وليّ الأمر | Open the parent app, choose a linked child, see attendance and notices, acknowledge or reply privately. A designated payer can open a statement or receipt. | Each child and each billing relationship is verified separately. A shared address grants no access. |
| Finance officer · مسؤول المالية | Due instalments, receipts, open pay records and reconciliation. Export a scoped ledger. | Financial records under separate tuition and salary permissions. |
| Platform operator · مسؤول المنصّة | School setup, support requests and service status. | Opens a school to give support and fix faults. The school is told, sees every access and can end it; everything is recorded (053). |

**Two cases to test.** A teacher who is also a parent can open their own child in guardian view and their assigned group in teacher view. A guardian authorised for one sibling cannot discover the other sibling or a different payer’s transactions through a statement, search result or notification.

---

## From enrolment to a published timetable

### Student and family directory · سجلات الطلاب والأسر

Capture the student’s school ID, name as supplied in Arabic, optional Latin spelling, date of birth, enrolment dates/status and effective group memberships. A guardian record holds name, relationship, a registered phone number, contact priority and optional email. An authorised administrator can open the dialler from the guardian’s record; other families cannot see the number. Record who may receive attendance updates and who can see or pay which charges. Allow multiple guardians, siblings, adult learners where relevant and family changes over time.

An administrator can create a student manually or preview a spreadsheet import. Flag possible duplicates for review. Preserve names and spelling as entered. A transfer ends one membership on its effective date, leaving older registers readable. A returning student reuses their record. Archiving a former student removes them from current rosters and preserves authorised historical access.

### Staff and groups · المعلّمون والمجموعات

The staff directory shows teacher name, contact details for authorised staff, active dates, teaching assignments and availability. Finance manages compensation privately. A group belongs to a programme and term and has a label chosen by the school, such as “Arabic beginners” or حلقة المراجعة. A pupil may attend several groups without being enrolled twice as a person.

### Weekly timetable · الجدول الدراسي

The office sets teaching days, term dates, sessions, room where relevant, group and teacher. Draft schedules stay with the office until publication. Block accidental double-booking of a group, room or teacher. Flag students with overlapping group assignments. Before publishing a change, show whose schedule it affects.

Support a recurring weekly slot, a single-day room or time change, a holiday, and a cancelled session. Display times in the school timezone. A cancelled session drops out of expected attendance. Later edits preserve previously taught sessions and submitted registers.

**Acceptance example.** A learner attends Arabic on Saturday and a Qur’an circle on Wednesday. A move to a later Arabic group next month changes only future Saturday rosters. Their Wednesday group, historical attendance and posted charges remain attributable to the original activity.

---

## Attendance, cover and family follow-up

### Teacher absence and cover · غياب المعلّمين والاستخلاف

A teacher submits a time range or the office enters it on their behalf. The office confirms it, sees affected sessions and can assign a free teacher, cancel a session or leave it explicitly uncovered. Publishing an assignment updates both timetables. A single-day substitute gets the relevant roster and an attendance action. The office retains responsibility for family announcements unless it grants cover staff specific rights. The administrator can correct a late change with a dated reason.

### Student attendance · حضور الطلاب

Open today’s roster for a session. Start pupils as unmarked, allow a deliberate “mark remaining present” action, and distinguish an untouched roster from a submitted one. Support حاضر، غائب، متأخر، غياب بعذر. An administrator sees missing submissions and can release records to the family portal under school policy. Record the actor, time and reason for a correction.

For schools taking attendance once per day, designate the daily register. For schools running independent classes, count expected registers by session. A student attending two sessions can have different marks. A cancelled session or an unsubmitted register never counts as a pupil absence.

### Reaching a family · الاتصال بوليّ الأمر

The office can choose an authorised guardian from the pupil’s record and tap the registered number to call. Display both the contact’s name and relationship before dialling. The office can do this immediately for an urgent case, including when the family has not installed the app or has disabled notifications.

**Example.** A pupil is absent and the office needs to speak to the family. The administrator opens the school record and calls the designated guardian. If the school also sends a notice, a phone call and an in-app acknowledgement are distinct events.


---

## The school inbox · صندوق رسائل المدرسة

The inbox is the official channel for a physical school. Staff open it from their usual home screen. Families can filter by child and see whether the sender is the school office or a particular class teacher. A post can be marked as important, pinned until a date and set to request acknowledgement.

| Sender | May address | Where replies go |
|---|---|---|
| School administration | All staff, teachers only, selected staff, all authorised guardians, or selected groups of families/students | Private office thread, assigned to a named staff member and marked open or resolved. |
| Class teacher | One or more currently assigned groups. Select their students, authorised guardians, or both. A teacher can also contact one linked family privately. | Private thread between the sender and the family or student. Staff access follows school policy. |
| Guardian | Reply to the office or class teacher, or start a private enquiry with the office for their child. | Only authorised staff and participants for that enquiry. Other class families see no replies or contact details. |
| Student | Read notices for enrolled classes and acknowledge when asked. | Direct questions to staff if enabled for their age group. Student-to-student messaging falls outside the pilot. |

### What happens when a teacher presses send

Draft in Arabic, select audience, preview the school, classes and unique recipient count, then publish. Deduplicate a guardian linked to two selected groups. Save the audience at send time. Recheck access at reading time after guardianship or staff changes. Administrators can archive or correct a notice. Show significant corrections to recipients and request a fresh acknowledgement when needed.

**Example.** The teacher for groups A and B posts “Wednesday’s Arabic lesson moves to room 3” to guardians in both groups. A mother with children in both receives one notice with both class labels. Her question about her son opens a private thread. The teacher sees who acknowledged and can remind the rest. A timetable edit remains a separate, authorised action.

### First release and later discussion

Include an in-app unread count, sent history, explicit acknowledgements and reminders to outstanding recipients. A staff view distinguishes unread, opened and acknowledged. Parents install the app from the school invitation and can allow push notifications. A discreet alert opens the relevant notice after sign-in. The inbox keeps the notice even when push is off. Only a parent’s explicit action counts as acknowledgement. For urgent follow-up the office can call the registered guardian directly. SMS is a later option.

If teachers identify a need for families or students to exchange ideas, add an opt-in, teacher-moderated class discussion with posting rights, reporting and thread closure. Keep personal matters such as attendance explanations and fee questions in private threads.

---

## Tuition and teacher pay

### Family tuition · الرسوم الدراسية

A child’s charge has a term, amount, due date and accountable payer. Finance can set instalments, approved discounts, waivers and opening balances. Record cash or transfer payments with a date, method, reference and allocation to one or several charges. Issue a uniquely numbered, school-branded Arabic receipt. A reprint keeps the original reference. A correction records a linked reversal or refund and the reason.

A payer can see their own receipts and remaining balance for the charges assigned to them. Finance can filter due, overdue and paid charges by term or family, and reconcile cash and transfers separately. Record unapplied credit if money comes in before its allocation is known.

### Teacher pay · أجور المعلّمين

Teacher pay is independent of tuition billed, collected, waived or overdue. If the last family in a class misses an instalment, the teacher’s agreed pay is unchanged. Finance records the agreed basis, period, approved amount due, adjustments, amount paid, payment date and reference. Start with entered and approved amounts. Confirm whether the school pays monthly, hourly, per class or a combination before specifying automatic calculations. Absences and cover can be reviewed as evidence for a separately approved adjustment.

| Illustrative entries in Algerian dinars (DA) | Statement after entry |
|---|---|
| Tuition of 12,000 DA, an approved discount of 2,000 DA and a payment of 4,000 DA | 6,000 DA outstanding. The receipt is for 4,000 DA. |
| Finance corrects that 4,000 DA payment to 3,500 DA using a reversal and replacement | 6,500 DA outstanding. Both references remain visible to finance. |
| Teacher pay due of 50,000 DA, with 30,000 DA already paid | 20,000 DA outstanding. |
| Director approves a 1,000 DA allowance for an additional cover session | 21,000 DA outstanding. The new entry identifies the session and approver. |

**Month-end output.** Produce the fee ledger, receipt list, outstanding balances and a restricted teacher-pay summary for the same period. After a period is closed, any further correction needs a recorded approval. The pilot records money received and paid outside the platform. Online collection, bank payouts and jurisdiction-specific payroll calculations are separate product decisions.

---

## A product other schools can buy

### School identity and configuration

One independent school is one tenant. For V1, propose a single downloadable Manbitna parent app. A school invitation opens the right branded workspace. Its family portal, invitations and receipts carry the school’s name, logo, contact details and approved accent. Manbitna appears as a small provider endorsement. The marketing site and platform operator console use the master brand. A campus may be recorded within the school. Shared records or group-level reporting across separately owned schools require a future, explicit agreement and permission model.

Each school chooses its timezone, currency, weekends, academic terms, attendance frequency, language preferences, digit/date display and enabled programmes. Offer a full-time day-school template with a school-wide calendar, classrooms and a daily office inbox. Configuration must also work when school two picks different days, fee terms and branding.

### From sign-up to exit

1. **Provision.** Verify the owner, name the school, configure its terms and assign school-level staff roles. Use a separate demo workspace to show other directors.
2. **Import and rehearse.** Reconcile the imported roster and opening balances with a person the school appoints. Publish a sample week and test each role before sending invitations.
3. **Operate.** Invite users, revoke leavers, roll the term forward and archive prior terms. Record changes to permissions, balances, pay, attendance, message audiences and exports with actor and date.
4. **Stay or leave.** Agree export recipients and retention with the school. Define a reversible suspension, a data-export window and closure terms before the first school goes live.

### Arabic from the start

Use RTL reading and focus order on mobile and desktop. Keep phone numbers, emails, IDs and mixed-script names legible in their natural direction. Test Arabic search with and without diacritics while preserving original spelling. Verify receipts, error messages and notifications with Arabic-speaking staff. A long school name must fit beside its logo. Check digit and date preferences on an actual printed receipt.

### Commercial hypothesis

> **Superseded 2026-12-09.** There is no subscription or pricing: schools use Manbitna free of charge. Assisted setup and data cleanup are offered as part of onboarding.

Offer one annual school subscription with an active-student band, including teacher, guardian and student access. Quote assisted setup and historical data cleanup separately when needed. Validate the pricing unit, local purchasing process and support expectations with independent directors before setting a price.

---

## Pilot, release and decisions

| Milestone | What must be demonstrated |
|---|---|
| Founding-school pilot | Reconciled roster, guardian links, teacher directory, schedules, absence/cover workflow, Arabic role-based access, parent app with push, school and class notices, acknowledgements, private replies, calls to registered guardians, DA receipts, independent teacher pay and school exports. |
| Ready for school two | An independent administrator sets up a differently branded school from the onboarding guide. Both schools can use different calendars and fees. Every access check stays within the correct school, family and role. Export and exit rehearsal succeeds. |
| Candidate extensions | Online payments, statutory payroll, course content and Qur’an progress tracking, moderated class discussions, SMS and consolidated multi-campus reporting. Prioritise from observed school demand. |

### Proposed pilot scorecard

- **Usage.** At least 90% of expected attendance registers submitted by the school’s cutoff across ten teaching days. A teacher should complete a typical roster on a phone without founder help.
- **Coverage.** Every affected class has a substitute, cancellation or documented uncovered status. Test at least one same-day change.
- **Communication.** An administrator reaches staff and families separately. A teacher reaches two assigned groups in a single notice. A linked parent opens the notice from a push, acknowledges once and replies privately. With push disabled, the notice remains in the inbox and an admin can call the registered guardian. An unrelated family cannot read it.
- **Finance.** Reconcile all balances in a sample of ten families and five staff, or everyone if smaller. Include a discount, partial payment, reversal and cover allowance.
- **Access.** Zero cross-school, unrelated-child or unauthorised pay disclosures in the agreed checks. Include exports, search, receipts and expired substitute access.
- **Independence.** A school administrator enrols a pupil, changes tomorrow’s timetable and closes a register without founder help. An invited student and guardian can each find their next relevant item in Arabic.

### Decisions before a technical specification

**Operating model.** What ages, student numbers and group sizes should the Algerian pilot serve? Which sessions, calendars and terms are in actual use?

**Money.** What are the family fee unit and instalment rules? Separately, are teachers paid monthly, hourly or by session? Which receipts, cash summaries and pay reports does the director use to close the month? Who approves corrections?

**Communication.** Who answers the office inbox and follows up by phone on urgent unacknowledged notices?

**Family access.** Which children get student accounts, and who verifies each guardian, registered number and payer?

**Adoption.** Which independent director will test the same product next? What would make them switch, and which parts of onboarding can school staff own?
