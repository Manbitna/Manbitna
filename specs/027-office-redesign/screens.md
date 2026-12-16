# 027 · Screen contract and review guide

Use the [interactive reference](../../design/mockups/027-office-redesign/index.html) locally or compare [PDF pages 1–11](../../design/mockups/027-office-redesign/screens.pdf). Page numbers below follow the PDF. The [requirements](spec.md) take precedence over fixture limitations. All names and records are fictional. The HTML embeds [IBM Plex Sans Arabic](../../static/fonts/OFL-IBMPlexSansArabic.txt) and [Noto Kufi Arabic](../../static/fonts/OFL-NotoKufiArabic.txt).

## Shared layout · FR-001–002

At 1440 px the right rail occupies 250 px. The work area has 24 px above, 3% viewport side gutters and up to 1220 px content width. Use the screenshot as the reference for desktop spacing, focus on the right first, and place the principal action opposite the title. Keep short secondary actions close to their subject. White panels sit 20 px apart on warm paper. Use one chronological table instead of repeating headers per group.

| Reference element | Waha / Sidr example |
| --- | --- |
| Canvas, surface, ink, muted text, divider | #F7F5EF, #FFFEFB, #212E2B, #56625D, #E3E1D8 |
| Header, primary action, selected state | #0F5A50, white text, gold lattice fading toward the title, #E5F3ED active rail with a 4 px right edge |
| Type | Noto Kufi Arabic 28 px page and 20 px section titles. IBM Plex Sans Arabic 18 px body, 17 px controls, 16 px supporting text |
| Geometry | 19 px header, 17 px panels, 10 px button corners. 46 px minimum control height. Table rows about 67 px high |
| Status | Green success, amber pending, red refusal or absence, blue-grey excused, neutral upcoming. Pair each with a word |
| Adaptation | Reference stacks the two main columns below 1191 px, scanner below 1051 px, offers القائمة at 960 px and below, and stacks record fields at 740 px and below |

At phone size retain the 013 day switcher and time axis for schedules. Keep visible field names on stacked records, a two-by-two attendance choice group and a reachable review action. At large text sizes allow wrapping rather than reducing text. Move focus to the new heading on navigation, into an opened dialog, and back to the trigger on dismissal. Announce results without requiring staff to find the changed row.

Rail order in this study is المكتب → الرئيسية, المتابعة اليومية → حصص اليوم / البحث في الحصص, التخطيط → الجدول الأسبوعي / المجموعات / جدول المجموعة, التواصل والإدارة → رسائل المدرسة / التقويم الدراسي. The school is above these and the operator and role below. سجلات الحضور المتأخرة is not in the primary run: it opens المزيد, ahead of the school community and administration (the user's decision, a departure from the reference; the home warning that led there is hidden for now, FR-004). Keep the parent selected during a session. Without a selected group, ask which group before opening its week. Other authorised destinations omitted from this study remain reachable.

## Screen inventory

### 1 · الرئيسية · FR-003–004, FR-007, FR-014

Greeting, school date and time, مسح بطاقات الطلاب and كتابة إعلان. Follow with the amber count and مراجعة السجلات (hidden for now, FR-004), then right-hand حصص اليوم (time, linked group, teacher) and left-hand مهام سريعة (تسجيل طالب, فتح مجموعة, جدول الأسبوع). Include fees only for authorised readers. Replace the warning with a short success line when clear. The quick registration preview begins with name, birth date and group and continues into the existing enrolment flow.

### 2 · حصص اليوم · FR-003, FR-007, FR-023

Header actions open entrance scanning and البحث في يوم آخر. Show the actionable warning, coverage summary, then time, group, teacher, room, register status and فتح الحصة. Below, آخر عمليات الدخول lists accepted entrance scans, count, pupil, group, operator, local time and permitted session link. No scans yet is a normal empty state.

### 3 · سجلات الحضور المتأخرة · FR-003–004

Today, this week and تحديد فترة operate on register dates. Show the selected range, outstanding total and reminded count. Each row has linked group, teacher, date, time, progress and تذكير المعلّم. Review the named recipient and message before إرسال التذكير. Show تم التذكير after delivery acceptance. Distinguish an empty period from an error.

### 4 · البحث في الحصص · FR-005, FR-007

From and through dates, المجموعة أو المعلّم, عرض الحصص and expandable بحث حسب القاعة أو الحالة. Group matches under dated headings. Show the same session columns and action as Today. إعادة ضبط البحث restores today and clears filters. إضافة حصة إضافية asks for group, date, time and available room. Show the date-only effect and reject conflicts.

### 5 · الجدول الأسبوعي · FR-006–007

The current published version comes first with effective date, year, session and group totals. Offer إعداد جدول جديد and عرض جدول مجموعة. Rightmost column gives start/end. Highlight today. Single cells show the group, time and room. Choosing عرض الأسماء on a simultaneous count selects the cell and reveals the corresponding table directly below with group, teacher, room, فتح الحصة and جدول المجموعة. Keep drafts/upcoming schedules and previous versions/publication history below. A draft cannot change the active week.

### 6 · المجموعات · FR-024

Header names the group, programme and year with اختيار مجموعة أخرى. Prioritise قائمة الطلاب, count, إضافة طالب, name search and as-of date. Each row shows the name, join date and إدارة العضوية. Transfer or end membership requires effective date and review. Secondary panel holds teacher and assignment date, capacity, weekly days, timetable link and إدارة المجموعة. Keep rename, assignment and archive separate from common roster work.

### 7 · جدول المجموعة · FR-006–008

Show group, teacher, school year, العودة إلى المجموعة, full date range, الأسبوع السابق / هذا الأسبوع / الأسبوع التالي. Keep the group's actual teaching intervals and seven day positions on desktop. State when there is no class today. Every occupied cell opens page 10 for that date. Returning must preserve group and week.

### 8 · رسائل المدرسة · FR-025

كتابة إعلان is the header action. Folders are الوارد, المرسل, المسودات, المحادثات الخاصة and الأرشيف. Explain each empty folder with its relevant next step. Put notification settings below. Compose with audience, title and text. حفظ كمسودة saves without delivery. مراجعة قبل الإرسال leads to audience review, تعديل الإعلان or تأكيد الإرسال.

### 9 · التقويم الدراسي · FR-026

Tabs are السنة والفصول, العطل والإغلاق, البرامج and القاعات. The header adds a term, holiday, programme or room respectively. Show year dates and تعديل السنة separately from the term list. Date rows show name, start, end, status and edit. Programme and room rows show name and edit. Keep إضافة سنة دراسية distinct from adding a term.

### 10 · Session · FR-007–013, FR-014, FR-023

Title حصة followed by group. Show local date, time, named return destination, teacher, room, register status and إدارة الحصة. Changes apply to the named occurrence and require a reason. Show available rooms or substitutes, or confirm cancellation with its consequences.

| State | Visible task |
| --- | --- |
| Upcoming outside the scan window | قائمة الطلاب and opening guidance. محاكاة بدء الحصة exists only in the prototype |
| Eligible for scanning | Place مسح بطاقات الطلاب beside تسجيل الباقين حاضرين above the roster. Open the scoped scanner, including any school-authorised early window |
| Writable | تسجيل الحضور, total, تسجيل الباقين حاضرين, numbered roster and large حاضر / غائب / متأخر / غائب بعذر choices |
| Partial | Highlight each selection with a check. Keep remaining count, breakdown, تراجع and أكمل التسجيل in a sticky footer |
| Complete draft | مراجعة وإرسال opens totals and named exceptions. تأكيد الإرسال submits |
| Scan window closed, manual work allowed | For authorised scanners keep the same button disabled with visible text such as انتهى المسح عند 16:00. يمكنك إكمال السجل يدويًا. Use the actual cutoff |
| Submitted | Read-only سجل الحضور with attribution. تصحيح السجل asks for pupil, corrected state and reason. سجل التصحيحات retains history |
| Cancelled | سبب إلغاء الحصة with no marking controls or implied absences |

**Proposed refinement to the reference.** The frozen mockup hides the button after closing. Keeping its position with a visible explanation helps staff distinguish a closed window from a missing permission. Do not offer the action to unauthorised users. Never fall back to entrance mode from this button.

### 11 · Scanner · FR-014–023, FR-027

Entrance heading مسح البطاقات عند المدخل with date, time and تحديد الحصة تلقائيًا. Classroom heading مسح بطاقات مجموعة followed by group, date, time and room. Back returns to the originating page. Show connection state, optional sound, framed camera preview and ضع البطاقة داخل الإطار. Place clear result text immediately below it. Show count, recent scans and classroom progress as permitted.

In production remove the mock employee selector, connectivity switch, drawing and sample card bank. Use the signed-in operator and actual camera. On missing permission explain how to enable it. On unsupported hardware offer another device or authorised manual marking. Never imply success while offline. The prototype label المدخل denotes a scan made in entrance mode. It is not location tracking.

## Reference day

On a fresh load, مدرسة المنار uses Tuesday 15 December 2026 at 18:05. The published sample week has 33 lessons across 16 groups. Four Tuesday lessons ran 14:00–16:00. الفجر and الإتقان meet 18:00–19:30. Reloading clears all simulated changes. The example clock stays fixed.

| Trial | Steps and expected observation |
| --- | --- |
| Entrance without prior selection | From home open مسح بطاقات الطلاب. Choose أسماء ناصر · الاستقبال. Scan إيمان مرزوق. Only الفجر receives a draft mark. Repeat and check the count stays one |
| Ambiguity | Scan بشرى حميد. Dismiss the choice and check no change. Repeat and select الإتقان. Only its draft changes |
| No match | Scan إيمان ربيع, then بطاقة غير معروفة. Neither adds a mark. Toggle دون اتصال and retry a valid card, then restore connectivity |
| Class boundary | Open today's الفجر session. Scan a blank pupil, then بطاقة من مجموعة أخرى. Only the first succeeds. Return to inspect source, actor and time |
| Closed states | Submit the completed register, then try the same gate card. On a fresh load cancel the target session and try again. Both attempts leave attendance unchanged |
| Navigation | Select Tuesday afternoon in the weekly grid. Open a row, go back, then open its group week. Verify the four names remain distinct and each date leads to its own session |
| History | Mark absent, fill remaining, undo, refill, review and submit. Correct one mark with a reason. Inspect the history and verify another date remains untouched |

**Production differences.** The fixture models a single browser tab and shows director navigation even while simulating a scanner operator. It cannot demonstrate real grants, simultaneous writers, cross-device updates, offline durability, camera permissions or alert delivery. The abbreviated enrolment, group administration and timetable dialogs show task entry points. Existing full workflows remain required. Test daily mode, partial overlaps, another school, both phone apps, camera hardware and actual access boundaries separately.
