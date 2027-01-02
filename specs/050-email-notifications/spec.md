# Feature Specification: Email and Push for Every Notification

**Feature Branch**: `050-email-notifications`

**Created**: 2026-12-25

**Status**: Draft

**Input**: "Every notification Manbitna sends can be received by push and by email, with a separate switch per category for each. Push texts say what happened, to whom and when; emails give more detail." Approved screens and decisions: [mockups](../../design/mockups/050-email-notifications/) (founder, two review rounds).

## Clarifications

### Session 2027-01-01

- [068 FR-027](../068-tuition/spec.md) adds one exception to the original email default. Verified payers start with tuition reminder email on. Keep explicit opt-outs. Other categories are unchanged.

### Session 2026-12-25

- Q: Email only when there is no active device? → A: No. The email switch means email, whether or not a push also arrives.
- Q: Default? → A: Email is off for every category, mandatory ones included.
- Q: Can mandatory categories be refused by email? → A: Yes. Only their push stays locked on.
- Q: Are child-specific items emailed? → A: Yes. This reverses 005 FR-034's "never".
- Q: Why did the push arrive? → A: Each notification says it: what happened, the child's first name and the date or time, a notice or activity title, a teacher's name. This reverses the generic-wording rule of 037.
- Q: Notices, suggestions and private threads have no title. Add one? → A: Yes, on all three, so notifications can name the item.
- Q: What stays behind sign-in? → A: The reason of a presence request, behaviour-note text and kind, message and post text, marks and money, in push and email alike.
- Q: Email volume? → A: The free email plan is too small. Move to a paid plan before release.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know why the phone buzzed (Priority: P1)

A guardian, teacher or director reads a notification and knows what happened without opening it.

**Why this priority**: Today almost every notification reads the same. This is worth shipping even without email.

**Independent Test**: Trigger each row of the inventory and compare the text shown on Android, iPhone and web.

**Acceptance Scenarios**:

1. **Given** a linked guardian of Salma, **When** her arrival is recorded at 07:52, **Then** the push says Salma arrived at school at 07:52.
2. **Given** a behaviour note about Salma, **When** it is delivered, **Then** the push names the teacher and Salma and shows no note text or kind.
3. **Given** an urgent presence request, **When** it is sent, **Then** the push asks the guardian to come for Salma and shows no reason.

### User Story 2 - Choose email per category (Priority: P2)

A person turns on email for the categories they want, separately in each school role.

**Why this priority**: It is the requested second channel and reaches people without the app.

**Independent Test**: Turn email on for one category, trigger one event in it and one outside it.

**Acceptance Scenarios**:

1. **Given** default settings, **When** an event occurs, **Then** only a monthly tuition reminder to an eligible verified payer generates email.
2. **Given** email on for "Attendance" and an active phone, **When** an absence is released, **Then** the guardian gets both the push and the email.
3. **Given** a mandatory category, **When** preferences are shown, **Then** push is locked on and email can be switched.
4. **Given** email on in the guardian role only, **When** the same person has a teacher event, **Then** no email is sent for it.

### User Story 3 - Read the details and leave easily (Priority: P3)

The email shows the details and a way to open the item or change preferences.

**Independent Test**: Open a received email and use both links.

**Acceptance Scenarios**:

1. **Given** a session change, **When** the email arrives, **Then** its subject is the push line and it lists child, group, date, time and room.
2. **Given** a link in the email, **When** access has ended since it was sent, **Then** sign-in leads to a safe "unavailable" page.
3. **Given** the footer link, **When** followed, **Then** the person reaches the preferences of that school role after signing in.

### Edge Cases

- No verified sign-in address: email switches are unavailable, with the reason shown; push is unaffected.
- Access, relationship or preference changes between the event and the send: nothing is sent.
- A guardian of two children concerned by one event: each message names only its own child.
- A notice to many people that is not about one child: names no child.
- Grouped events (progress, suggestions): one push and one email per 15 minutes.
- Daily email capacity reached: sign-in codes still go out; notification emails wait and are dropped after 23 hours.
- A writer puts private information in a title: it shows on lock screens and in email; FR-022's warning is the safeguard.
- A long title: the push line shortens the title, the email shows it whole.
- A cancelled or withdrawn item still waiting to be sent: the outdated message is not sent. Withdrawing a behaviour note still sends nothing.

## Requirements *(mandatory)*

### Functional Requirements

**Channels and preferences**

- **FR-001**: Every notification in the inventory below MUST be available by push and by email, to the recipients defined by the feature that owns the event. The person who acted is never notified.
- **FR-002**: Preferences MUST show, per active school role, one push switch and one email switch for each category that reaches that role, on web, Android and iPhone.
- **FR-003**: Push switches keep their current behaviour: on by default; the three mandatory categories (urgent presence requests, essential notices, absence and cover) locked on.
- **FR-004**: Email switches MUST default off except for monthly tuition reminders to verified payers (068 FR-027). Every email switch can be changed.
- **FR-005**: Email MUST be sent according to its own switch, whatever the state of push, devices or the other role.
- **FR-006**: Email needs a verified sign-in address. Demo workspaces use their mailbox instead.
- **FR-007**: A person who had opted in to the earlier fallback email MUST start with email on for essential and school notices.

**Wording**

- **FR-008**: Each notification MUST say what happened, and where it applies the child's first name, the date or time, the notice, activity or thread title, the group and the teacher's name. Publishing, correcting, reminding, changing, cancelling and restoring MUST read differently.
- **FR-009**: The push title stays the school name. The email subject is the push line.
- **FR-010**: The email MUST show that line, a details table (as relevant: child's full name, group, date, time, room, title, sender), one button to open the item, the category, a link to preferences and the school's identity.
- **FR-011**: Push and email MUST NOT contain the reason of a presence request, behaviour-note text or kind, message or post text, attendance reasons, marks, amounts or contact details.
- **FR-012**: A message MUST name only people the recipient is allowed to see at send time.
- **FR-013**: All wording is Arabic first and right to left, with French and English as for the rest of the product, reviewed by an Arabic-speaking school user before release.

**Titles**

- **FR-019**: A notice, a suggestion and a private thread MUST offer an optional title of up to 120 characters when written, on web, Android, iPhone and the assistant connector where it can write them.
- **FR-020**: The title MUST show in lists and on the item's page to the same people who can read the item. A notice correction can change it.
- **FR-021**: Items without a title, including all existing ones, MUST read correctly in lists and notifications.
- **FR-022**: The title field MUST warn the writer that the title appears on lock screens and in email.

**Exact content**

- **FR-023**: Every notification MUST reproduce the approved content in [contracts/content.md](contracts/content.md): the line, the detail rows with their labels and order, and the email button and footer. Where the product does not yet hold a value a line or detail shows, this feature MUST provide it rather than drop it from the message. A value that is optional for the writer (a title, a room, a place) is left out when absent.

**Delivery**

- **FR-014**: Access, role, relationship, preference and relevance MUST be re-checked when each email is sent and again when its link is opened. A link never grants access.
- **FR-015**: One event MUST produce at most one email per recipient, grouped where push is grouped. Retries follow the push limits; nothing is sent more than 23 hours after the event.
- **FR-016**: Notification emails MUST never use the capacity reserved for sign-in codes, and skipped ones MUST be recorded and visible to the operator, without content.
- **FR-017**: Demo workspaces MUST put every notification email in the demo mailbox and send nothing outside. New school data ships with demo preferences.
- **FR-018**: Android, iPhone, web and the assistant connector MUST offer the same preferences.

### Notification inventory

*Amended 2026-12-31 by 066: guardians are also told of a weekly lesson change and of a change undone after its notice left. Each opens the child's week on that lesson (066 FR-031, FR-033).*

Example lines from the approved mockup; names and times are filled in per event.

| Recipient | Event | Category | Example line |
|---|---|---|---|
| Verified payer | Outstanding monthly tuition on a scheduled day (068) | Tuition reminders | نرجو زيارة مكتب المالية بالمدرسة لتسديد رسوم جانفي 2027. |
| Guardian | Urgent presence request sent or reminded | Urgent presence | طلب عاجل: نرجو حضوركم للمدرسة من أجل سلمى |
| Guardian | Urgent presence request cancelled | Urgent presence | أُلغي طلب الحضور الخاص بسلمى، لا حاجة للمجيء |
| Guardian | Urgent notice, correction, reminder | Essential | إعلان ضروري: إغلاق المدرسة غدًا. يُرجى تأكيد الاطلاع |
| Guardian | Activity rescheduled or cancelled | Essential | تغيّر موعد «الرحلة إلى المكتبة» إلى السبت 16 يناير |
| Guardian | Other notice, correction, reminder | School notices | إعلان جديد: اجتماع أولياء الأمور |
| Guardian | Non-urgent presence request | School notices | المدرسة تطلب حضوركم هذا الأسبوع بخصوص سلمى |
| Student | Voice lesson started (052 FR-006–008) | Voice lessons | بدأت المعلّمة أمينة بوزيد حصّة صوتية للثانية أ |
| Guardian | Voice lesson started for a linked child (052 FR-006–008) | Voice lessons | بدأت حصّة عمر الصوتية مع المعلّمة أمينة بوزيد |
| Guardian | Extra session published, changed, cancelled | School notices | حصة إضافية لسلمى: الأربعاء 13 يناير على 16:00 |
| Guardian | Session cancelled or restored | School notices | أُلغيت حصة سلمى اليوم على 16:00 |
| Guardian | Activity invitation or reminder | School notices | دعوة لسلمى: «الرحلة إلى المكتبة» السبت 9 يناير |
| Guardian or staff | Asked to supervise an activity | School notices | طُلب منكم المرافقة في «الرحلة إلى المكتبة» |
| Guardian | Absence or lateness released | Attendance | سُجّل تأخّر سلمى عن حصة اليوم |
| Guardian | Arrival scan | Attendance | وصلت سلمى إلى المدرسة على 07:52 |
| Guardian | Progress saved | Progress | تحديث جديد في متابعة سلمى: حفظ ومراجعة |
| Guardian | Behaviour note delivered, corrected, reminded | Teacher notes | ملاحظة جديدة من الأستاذة مريم حول سلمى |
| Guardian | Author replies under a note | Teacher notes | ردّت الأستاذة مريم على رسالتكم حول سلمى |
| Any | Thread reply | Private messages | ردّ جديد من الإدارة على «طلب شهادة مدرسية» |
| Any | Conversation post | Conversations | رسالة جديدة في محادثة «فوج الهدى» |
| Any author | Suggestion decided | Suggestions | صدر قرار بخصوص اقتراحكم: اعتُمد |
| Teacher | Cover decided or changed | Cover | تعويض: حصة فوج الهدى غدًا 16:00 |
| Teacher | Own absence confirmed or withdrawn | Cover | تم تأكيد غيابكم يوم 13 يناير |
| Teacher | Office cancels or restores own session | Cover | ألغت الإدارة حصتكم مع فوج الهدى اليوم 16:00 |
| Teacher | Register reminder | Register reminders | تذكير: سجل حضور فوج الهدى لم يُملأ بعد |
| Teacher | Own extra session changed by someone else | Extra sessions | أضافت الإدارة حصة إضافية لكم: 13 يناير 16:00 |
| Teacher | Note acknowledged or answered | Teacher notes | ردّ وليّ أمر سلمى على ملاحظتكم |
| Staff | Notice to staff | Essential or School notices | إعلان جديد للطاقم: اجتماع الأساتذة |
| Director, cover lead | Teacher absence reported | Cover | غياب الأستاذة مريم يوم 13 يناير: حصتان تحتاجان تعويضًا |
| Direction | Teacher cancels own session | Cover | ألغى الأستاذ يوسف حصة فوج الهدى اليوم 16:00 |
| Follow-up owner, backup | Urgent request unanswered or "call me" | Urgent presence | لا ردّ على طلب الحضور العاجل الخاص بسلمى: يلزم الاتصال |
| Direction | Teacher adds, edits, cancels extra session | Extra sessions | أضافت الأستاذة مريم حصة إضافية: 13 يناير 16:00 |
| Direction | Note sent to direction, or family reply | Teacher notes | أرسلت الأستاذة مريم ملاحظة إلى الإدارة حول سلمى |
| Director | New suggestion | Suggestions | اقتراحان جديدان بانتظار المراجعة |
| Office | Enquiry to assign, thread assigned | Private messages | استفسار جديد من وليّ أمر: «طلب شهادة مدرسية» |

### Rules this feature changes

| Earlier rule | Change |
|---|---|
| 005 FR-026: email only for notices, only without an active device | Replaced by FR-001 to FR-005 |
| 005 FR-034: child-specific items never emailed | Reversed |
| 037 FR-005, FR-017 to FR-020, FR-022, FR-024 (generic line): no names or detail | Replaced by FR-008 to FR-012 |
| 037 FR-013: email fallback | Replaced by FR-005 |
| 038 SC-005, 039 FR-028 and FR-034, 040 FR-035, 047 lock-screen text: no names | Replaced by FR-008 to FR-012; their limits on reasons and note text stay |

Recipients, categories, triggers and access rules of those features do not change.

### Key Entities

- **Notification preference**: person's school role, category, channel (push or email), on or off.
- **Notification message**: event, recipient, channel, the facts it shows, delivery outcome.

## Success Criteria *(mandatory)*

- **SC-001**: Every inventory row can be received by push and by email in a test school. With default settings only the tuition row produces email for eligible verified payers.
- **SC-002**: For each row, a school user can say what happened and about whom from the notification alone; at least four of five do so for ten sampled rows.
- **SC-003**: No push or email in any test contains a reason, note or message text, mark or amount.
- **SC-004**: Tests with two schools, unrelated guardians and ended relationships show no name or item to anyone not entitled to it.
- **SC-005**: A person changes an email switch in under one minute on phone and web.
- **SC-006**: A day of normal school activity exhausts neither email capacity nor sign-in code delivery.

## Assumptions

- Recipients and categories are those the product uses today.
- Lock screens can be read by people nearby; the founder accepts first names and event descriptions there.
- Email content passes through the email provider. Using real school data still depends on the pending data-handling decision.
- One-click unsubscribe without sign-in, SMS and digests are out of scope.

## Dependencies

- A paid email plan before release, recorded as a decision in this feature's plan (constitution, Cost and vendors) and set up through infrastructure as code.
- 030 for suggestions.
- 005, 037 to 041 and 047 for events, recipients and delivery.

## Amendment (2026-12-30): mobile preferences UX

Approved in [mockups](../../design/mockups/062-mobile-screen-fixes/) (iOS and Android parity):

- Toggling a push or email switch updates optimistically with no top spinner, no layout jump, and no freezing of other switches. Writes run quietly; if one fails, only that switch reverts and a floating error toast appears above the bottom bar.
- When push is unavailable on the current device, show `inbox-push-unavailable` in an info banner above the category card and keep push switches editable so preferences still apply on other devices.
- Group mandatory categories first, render the `الفئة | إشعار | بريد` table header with hairline dividers between rows, show the account email line when available, and omit the redundant 037 "turn off optional alerts" button on iPhone (matching Android).
