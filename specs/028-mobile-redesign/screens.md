# Mobile screen contract

[Requirements](spec.md) · [Interactive reference](../../design/mockups/028-mobile-redesign/index.html) · [Gallery](../../design/mockups/028-mobile-redesign/screens.pdf)

## Reference day and gallery

مدرسة المنار, director خالد بن عيسى, Tuesday 15 December 2026 at 18:05 school time. Four unfinished classes ran 14:00–16:00 (سنابل الخير، أهل الذكر، نور الهدى، الرياحين). الفجر and الإتقان run 18:00–19:30 in rooms 1 and 2. Each sample register has seven rows. Refresh the offline HTML to reset it. Sample cards, sends, timing, totals and access are simulated.

| PDF page | Left to right | Requirements |
| --- | --- | --- |
| 1 | Home, selected week, entrance | FR-001–005, 009–013 |
| 2 | Today, missing registers, active register | FR-003–008 |
| 3 | More, groups, pupil | FR-002, 018–019 |
| 4 | Programmes, inbox, fees | FR-014–021 |
| 5 | Overdue register, scoped scanner, accepted card | FR-007–013 |
| 6 | Friday occurrence, recipient picker, announcement review | FR-005, 015–017 |
| 7 | Private queue, detail, director response | FR-029–030 |
| 8 | Fee statement, pupil progress, repetition map | FR-031, E01 |

## M01 · Shell and navigation

Use the handset area only. Exclude the desktop frame, screen index and simulator controls. At 390 logical units use 16 side insets, 10–16 between related surfaces, 14 internal padding, roughly 17 body, 15 secondary, 17–19 bold section headings and 22 greeting. Match the shared Arabic typography, warm background, white lists, fine separators, deep green primary actions, mint selection and amber warning with text. Reserve the lattice for the home and fee summaries. Use shared design tokens, platform safe areas and scalable equivalents. Keep ordinary actions at least 48 high. Wrap dense actions and allow days to scroll at large text before shrinking labels.

One top bar. Home shows school and account. A pushed page shows رجوع on the RTL leading edge, page title and contextual action. System Back and the RTL back gesture close the top sheet first, then return to the originating row. Preserve unfinished work. On main screens the fixed bottom order from right to left is الرئيسية، الجدول، المسح، الرسائل، المزيد. Label every icon. Emphasise the scanner and separately indicate the selected destination. Hide the scanner without a grant. In a register replace this bar with the relevant attendance controls.

المزيد opens a full-height searchable list. Include Today, missing registers, students, groups, calendar, fees, week, messages, absences, cover and settings. Preserve the full authorised 015/017 directory grouped by school section, including release queue and publishing tasks beyond this sample. Keep global people search distinct from filtering services. Give no matches a clear-search action.

## M02 · Home, Today and outstanding work

The office Home opens with one green app bar, full width from the top of the screen, as on the responsive web: the school logo, name and role · person in its first row (tapping the row opens the account and school switch), then the greeting, the date and time, the lesson status and مسح الحضور. No separate white school header on Home; other pages keep theirs. Amended 2026-12-18.

Home order is school identity, date and greeting, live or next lesson summary with مسح الحضور, actionable overdue count, current rows with كل حصص اليوم, completed/total and group occupancy, then absentees, registration and announcement actions. Remove resolved alerts. If none are active, show the next real class or an explicit quiet day. No fictitious zero while loading.

حصص اليوم shows school date, session count, coverage, pending work, current classes, upcoming and earlier intervals as applicable. Provide a direct path to cover only when needed. السجلات الناقصة groups by actual date, oldest first. Separate bold group from teacher and isolated time range. Both the row and فتح السجل open the same occurrence. تذكير المعلّم opens recipient, class, time and text for confirmation. Show تم التذكير on success and a retryable failure otherwise. Never remind a future or already completed class.

## M03 · Weekly agenda

Show month/year and اليوم above a single seven-day school-order strip. Each target has weekday and day number. Repeat the full selected date and publication state below. Make the selected day visible. Preserve previous/next week access and return to today. Show the academic year and effective publication date separately.

Order intervals chronologically. Replace empty hourly slots with a time heading and count followed by all matching rows. Give overlapping lessons their actual times and independent rows, even when four start together. Keep group, teacher, room, status and disclosure visible. Show closure or no lessons and العودة إلى اليوم when appropriate. Below the agenda, تنبيهات التخطيط opens grouped warnings with affected dates, groups and resolution paths. Coalesce identical warnings without hiding distinct conflicts. Preserve advisory versus blocking rules.

From Home, Today, Week, group, pupil timetable, outstanding work or permitted scan history, one tap on a dated lesson opens M04. Never stop at an informational sheet. Test Wednesday 16, Friday 18 and Saturday 19 separately after submitting Tuesday's الفجر.

## M04 · Dated session

Show تسجيل الحضور, group, status, date, time range, room and effective teacher. Keep long names readable. Use the same roster identity across entry points.

| State | Visible behaviour |
| --- | --- |
| Upcoming outside opening window | قادمة, opening guidance and authorised roster. No marking or scan action yet. |
| Open | Prominent مسح بطاقات هذه الحصة when allowed, pupil rows and anchored progress. |
| Ended and still editable | متأخر, amber انتهت الحصة. يمكنك إكمال السجل يدويًا. with secondary مسح بطاقات هذه الحصة. Manual rows immediately below. |
| Submitted | تم الإرسال and saved statuses. No scanning or bulk edit. Separate authorised correction path. |
| Cancelled, withdrawn, locked or inaccessible | Explain the permitted state. No attendance writes. Hide protected details when access expires. |

Each row shows identity, لم يُسجّل or selected status, then حاضر، غائب، متأخر، غائب بعذر. Differentiate same-name pupils using an authorised identifier. The footer shows remaining/total and تراجع. تسجيل الباقين حاضرين fills blanks only. Undo affects the last local change without rolling back another operator. At zero remaining show مراجعة السجل. Review shows group, date, totals by status, return to edit and تأكيد الإرسال. Keep last row above footer. A changed record requires reconciliation and renewed review.

## M05 · Scanner decision table

Entrance title مسح عند المدخل. Class mode shows group, date, time and room, plus explicit late context when relevant. Show camera frame, ضع رمز البطاقة داخل الإطار, a stop/back action and a result announced without relying on colour. Keep a permitted recent list scoped to the active context. No footage or raw card data in the list. Return to the register with marks intact.

| Input | Result and permitted effect |
| --- | --- |
| Entrance, one eligible register | Show pupil, class, room and result. Mark a blank present once and resume. |
| Entrance, multiple distinct matches | Pause. Show only permitted group, room, teacher and time choices. Recheck chosen register. Cancel writes nothing. |
| Same daily register through two lessons | One candidate. Apply the daily anchor and cutoff. |
| No match, wrong school, invalid, expired or out of scope | Neutral refusal. Never identify a hidden pupil or suggest a restricted group. |
| Scoped card in roster | Consider only the selected register. Apply FR-012 to an overdue register. Another active lesson cannot intercept it. |
| Duplicate, existing manual exception or simultaneous scan | Preserve status. Explain already recorded. No second arrival effect. |
| Permission denied, camera missing, offline or unknown result | Explain next step, retry or permitted manual path. Reconcile uncertain results before repeat. |
| Background, identity change or loss of grant | Stop capture, clear protected results, verify again on resume. |

Reproduce with آدم منصور twice, then حصّتان متاحتان and بلا حصة. From overdue أهل الذكر scan ريم جمال, try بطاقة من مجموعة أخرى and return. Only the selected row changed. The sample buttons stand in for camera input.

## M06 · Messages

Show رسائل المدرسة with خيارات, then إعلان جديد and الوارد، المرسل، المسودات، الأرشيف. Put messages or folder-specific empty recovery immediately below. Keep المحادثات الخاصة separate. خيارات contains notification and inbox settings. Open, archive and restore preserve folder context. Reopening a draft enters M07. Home and inbox use the same composer.

## M07 · Composer and review

Use a bottom sheet with إغلاق. Place المستلمون and an unmistakable اختر المستلمين row above العنوان and نص الإعلان. Keep مراجعة and حفظ مسودة accessible with the keyboard. Selecting the row preserves all typed text. Show the current choice and تغيير المستلمين on return.

| Choice | Further selection |
| --- | --- |
| جميع الأسر | All authorised guardians in this school |
| جميع الموظفين | All eligible school staff |
| المعلّمون فقط | Eligible teachers |
| موظفون محدّدون | Search and select one or more staff |
| مجموعات محدّدة | Select الأسر, الطلاب or الأسر والطلاب and one or more authorised groups |

Only show choices the sender may use. A group-only teacher sees assigned groups and permitted recipient types. In the picker retain checked rows through search. Changing category resets dependent choices. إلغاء restores the prior selection. تأكيد الاختيار validates and returns. Incomplete drafts may remain unaddressed. Reopening must never broaden a stale selection.

مراجعة الإعلان shows school, recipient type and labels, unique count, title and full body. تعديل الإعلان restores all fields. حفظ مسودة sends nothing. Production تأكيد الإرسال replaces إرسال تجريبي. Confirm once, show the sent item and retire the sent draft. Failure retains editable text. In the fixture الفجر and الإتقان share a pupil. Selecting both types gives 26 simulated recipients. Switching to أمينة شريف alone must yield one. Actual counts use authorised identities and 005 delivery contexts, never display names.

## M08 · Groups, pupils and profile

Show group and occupied-seat totals with units. Search by group or teacher. A group opens teacher, dated lesson and pupil roster. Search pupils by name or school number. Profile header combines optional photo or initial, name, number and status once. Prioritise سجل الحضور and جدول الطالب. Tabs are نبذة، الأسرة، المجموعات، السجل. Keep personal details and verified family links available. إدارة contains editing and photo actions, then separated graduation and withdrawal with confirmation. Return to the same pupil and tab.

## M09 · Calendar

التقويم والبنية uses السنوات، العطل، البرامج، القاعات. Keep years and terms, closures and room operations. Programmes list name and teaching days. إضافة برنامج or a row opens a separate form with اسم البرنامج, أيام المدرسة المعتادة selected for a new programme, or تحديد أيام مختلفة revealing seven named toggles. Editing restores the saved mode. Validate name and custom days. حفظ البرنامج returns to the list. Cancel leaves it untouched.

## M10 · Fees

متابعة الرسوم uses one summary with المتبقي as the headline, منه متأخر and المحصّل beneath. The sample shows 2,500.00 DZD remaining including 1,200.00 overdue, and 2,500.00 collected. Never add overdue twice. Label the summary scope independently of list filters. Provide name search and الكل، متأخر، مستحق، مدفوع. Each row gives pupil, status and exact remaining currency amount. Filter changes preserve the query. Clearing a query preserves status. Distinguish zero due, no results and unavailable data.

## V2 changes to M01–M10

Where a screen description above differs, the requirement in [spec.md](spec.md) applies.

| Screens | Requirements |
|---|---|
| M01, M08, M10 | FR-028 |
| M02, M04 | FR-025 |
| M04, M05 | FR-026 |
| M05 | FR-027 |
| M06 | FR-029, FR-030 |
| M08 | E01 (exploration, not delivered) |
| M10 | FR-031 |
| M12 | FR-032 |

## M12 · Account (حسابي)

A menu, not a form. The top bar says حسابي; the page adds no second heading. Rows, one card, right to left: بياناتي (the email as secondary text), اللغة (current language), المظهر (current appearance), تفضيلات التنبيهات, الأجهزة المتصلة (how many). Below the card, تسجيل الخروج as a secondary button. Each row pushes its own page with رجوع.

- **بياناتي**: the email, then one row per school with the person's name there, role and school. Read only, with «يصحّح مكتب المدرسة الاسم» under the list.
- **اللغة** and **المظهر**: one choice list each. Tapping an option saves it, shows «تم الحفظ» or the error on the same page, and keeps the old choice if the school refuses.
- **الأجهزة المتصلة**: this device first, then the others, each with app or device name and last use. تسجيل الخروج من كل الأجهزة sits at the bottom in red and asks for confirmation.

## M11 · Implementation handoff and evidence

Keep both platforms in each slice. Order: shell and occurrence identity, attendance and camera, messages and suggestions, then directories, calendar and fees.

Capture the gallery states on both platforms with fictional data. Also test narrow and large phones, large text, screen readers, keyboard, native back, RTL times and mixed digits, offline recovery, denied camera, cross-school access, revoked grants and simultaneous changes. Run the existing platform parity checks. Review at 320, 390 and 440 logical widths where supported. Test physical cameras and staff usability separately. A browser walkthrough alone cannot establish native acceptance.
