# Data view inventory

64 lists and tables, measured on the demo school (commit 1ab32928) on 23 December 2026 at 1280 x 900 and 390 x 844. Heights are row heights in px. "Not seen" means the demo had no rows there. "Not measured" means the list was read in code only.

## Daily work

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| حصص اليوم · Sessions today | office/today | Office | of-table | 81–134 | 143–235 | Three text links per row; room and register wrap to two lines; first row at 984 px on a phone | Day list | — | Change, cancel, call guardians |
| البحث في الحصص · Session search | office/sessions | Office | of-table, one per day | 81–134 | 143–235 | Five filter fields; help text; links hidden in a tinted footer; first row at 1,113 px on a phone | Day list | — | Change, cancel, call guardians |
| سجلات الحضور المتأخرة · Late registers | registers/outstanding | Office | of-table | 71 | 200 | Two cards above the list; chevron before the name; reminder button is right, the rest is not | Queue | Remind | Open register, teacher page |
| مكتب التعويض · Cover desk | cover | Office, cover | table + state | 67–68 | 181 | Native browser date field; heading-size title; row name is not a link | Queue | Decide | Decision log |
| الطلاب الغائبون · Absent pupils | attendance/absent | Office | table + state | 70–71 | 167 | Filled primary button on every row; second line under the chip | Queue | Call | Attendance record |
| غيابات المعلّمين · Teacher absences | absences | Office | table + state | 60–61 | 134 | Native date fields; ISO dates; add action is an unlabelled icon | Queue | Confirm (when reported) | Open |
| إصدار الحضور · Register release | registers/release | Office | table-responsive | not seen (empty) | not seen | Counts column has no phone label; filled primary on every row | Queue | Release | Open register |
| الحصص الإضافية · Extra sessions | office/extra-sessions | Office | of-table xs-table | 78 | 64 | Two chip rows, a summary and a button before the list | Day list | Mark seen (unseen only) | Change, cancel |
| طلبات الحضور · Presence requests | presence | Office | shared table macro | 56 | 73–142 | Table stops at 448 px and scrolls inside the page | Queue | Call (no answer) | Remind, cancel |
| طلب جماعي · Group presence request | presence/groups/:id | Office | shared table macro | 56 | not measured | Same inner scroll; counts shown as neutral chips | Queue | Call | Record handover |
| الحصص المتأثرة · Sessions hit by an absence | absences/:id | Office, teacher | table + state | 92–93 | not measured | Tallest office rows after the grants list | Queue | Decide | Decision log |
| سجل قرارات التعويض · Cover log | cover/…/history | Office | table + state | not seen (empty) | not seen | Two note paragraphs in one cell | Day list | — | — |
| مسودّات للنشر · Drafts to publish | office/changes | Office | two table-responsive | 56 | 304–333 | Round checkboxes look like radio buttons; name is the checkbox label; publish button under the tables | Queue | Discard | Edit |
| سجل الحضور (المكتب) · Register, office view | sessions/:id/register | Office | of-table, of-list | not measured | not measured | Own list markup for exceptions | Directory | Correct | History |

## People

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| الطلاب · Students | students | Office, finance | shared table macro | 77 office, 56 finance | 95 | Solid black selected filter; stat cards repeat the filters; two print buttons in the filter bar; no group column | Directory | — | Call guardian, request presence, message, edit |
| أولياء الأمور · Guardians | guardians | Office | hand-copied table and list | 56 | 90 | No filter for «unverified»; phone number and its chip share a cell | Directory | — | Call, verify number |
| المعلّمون · Teachers | office/staff | Office | shared table macro | 61–68 | 90–142 | Four stat cards; contract, period and expiry chip stacked in cells | Directory | — | Timetable, message, end contract |
| الموظفون · Employees | admin/employees | Office | shared table macro | 61–62 | 90 | Same page as teachers with other columns | Directory | — | Message, end contract |
| الأشخاص · People and access | admin/people | Office | own people-directory table | 61–63 | 260 | Name and pencil open the same dialog; facets are bordered buttons; 0 rows on a phone screen | Directory | — | Edit, invite, end access |
| الصلاحيات الحسّاسة · Sensitive permissions | admin/grants | Office | ul.people | 143–144 | 210 | Not a table; English reasons («role default»); reversed ISO date | Settings list | — | Revoke |
| وصول الدعم · Support access | admin/support | Office | ul.people | not seen (empty) | not seen | Same as permissions | Settings list | — | Revoke |
| التكرارات المحتملة · Possible duplicates | students/duplicates | Office | two-column cards | not seen (empty) | not seen | Comparison, not a list: stays a card pair | Queue | Compare | — |
| استيراد: الصفوف · Import rows | students/import/:id | Office | hand-copied table and list | not measured | not measured | Decision form inside the row | Queue | Decide | — |
| استيراد: السجل · Import history | students/import | Office | ul.rows | not measured | not measured | Counts and status in one trailing slot | Day list | — | — |
| سجلّ التدقيق · Audit log | admin/audit | Office | shared table macro | 64–65 | 90–136 | Name wraps to two lines while Details stays empty; ISO time; filled filter button | Day list | — | — |

## Groups and time

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| المجموعات · Groups | office/groups | Office | shared table macro | 56 | 113–142 | Archived hidden behind a round checkbox; first row at 742 px on a phone | Directory | — | Timetable, roster, archive |
| قائمة المجموعة · Group roster (office) | office/groups/:id | Office | table-responsive | 56 | not measured | Two text links per row, second destructive and same colour | Directory | — | Transfer, end membership |
| الجداول الأسبوعية · Timetables | office/timetables | Office | of-week, cards, tt-periods lists | 75–131 | not measured | Week overview stays; versions are three different lists | Settings list | — | Preview, change |
| سجل النشر · Publications | office/publications | Office | table-responsive | 56 | not measured | Status is plain text, not a chip | Day list | — | — |
| السنوات والفصول · Years and terms | office/calendar | Office | table-responsive in cards | 56 closed | 325 | Edit form unfolds inside the row, against 013 FR-021; add as link under the table | Settings list | — | Edit |
| العطل والإغلاق · Closures | office/calendar?tab | Office | table-responsive | not measured | not measured | Edit and withdraw unfold inside the row | Settings list | — | Edit, withdraw |
| البرامج · Programmes | office/calendar?tab | Office | table-responsive | not measured | not measured | Edit unfolds inside the row | Settings list | — | Edit |
| القاعات · Rooms | office/calendar?tab | Office | table-responsive | not measured | not measured | Archive button hidden in the edit fold, no confirmation | Settings list | — | Edit, timetable, archive |

## School

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| الجرد · Inventory | office/inventory | Office | shared table macro | 56 | 67–96 | Best page today; the number is the only link | Directory | — | Edit, retire |
| تاريخ العنصر · Item history | office/inventory/:id | Office | ul.rows | not measured | not measured | One of four history styles | Day list | — | — |
| أنواع الحصص الإضافية · Extra session types | …/extra-session-types | Office | ul.rows of forms | 73 | not measured | Every row is an open form repeating its label | Settings list | — | Rename, hide |
| الفروع · Campuses | admin/campuses | Office | ul.campuses | not measured | not measured | Bare text and a button, no card | Settings list | — | Archive |

## Money

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| متابعة الرسوم · Fee follow-up | finance/tuition | Office, finance | shared table macro | 64–85 | 142–165 | Nine columns; amounts wrap onto two lines; first row at 1,189 px on a phone | Queue | Take payment | Open charge, open payer |
| اختيار الدافع · Choose payer | finance/…/payers | Office, finance | bare ul of links | 28 | 28 | Rows below the 44 px target; no balance, no children | Directory | — | Take payment, statement |
| حساب الدافع · Payer account | finance/…/payers/:id | Office, finance | shared table macro ×2 | 56 | not measured | Two tables with different column order | Directory | — | Open charge, receipt |
| جداول الرسوم · Fee schedules | finance/…/schedules | Office, finance | table and a second ul.rows | 56 + 44 | not measured | Archive lives in a broken second list under the table | Settings list | — | Generate month, archive |
| المطابقة اليومية · Reconciliation | finance/…/reconciliation | Office, finance | shared table macro ×2 | not seen (empty) | not seen | Dates typed as text | Day list | — | Receipt |
| المستحَق: أقساط وتعديلات وتوزيع · Charge details | finance/…/charges/:id | Office, finance | shared table macro ×3 | 56 | not measured | Fine once numbers line up | Directory | — | — |

## Messages

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| رسائل المدرسة · Notices | inbox | Everyone | table + state | 73–156 (guardian) | not measured | Whole message is the link; up to four badges in the status cell | Day list | — | Archive |
| المحادثات الخاصة · Private threads | inbox/threads | Everyone | sched-rows | 68 | not measured | Not a table although notices are | Day list | Claim (queue) | — |
| المسودات · Notice drafts | inbox/drafts | Office, teacher | sched-rows | not seen (empty) | not seen | New-draft button in the page body | Directory | — | Delete |
| من فتح الإعلان · Notice recipients | inbox/notices/:id/status | Office, teacher | table + state | not measured | not measured | No «not opened» view | Directory | — | — |
| الإشعارات · Notifications | notifications | Everyone | center-list | 72–73 | 72–101 | Filters are buttons mixed with a settings link | Day list | — | — |
| صندوق الاقتراحات · Suggestions | suggestions | Office, teacher, guardian | table + state | 61–100 | 113–146 | Whole text is the link and sets the row height | Queue | Reply | — |
| ملاحظات السلوك · Behaviour notes | behaviour-notes | Office, teacher | bn-table | 56 | 309–366 | The date is the link, not the pupil; quick buttons and a form both filter | Day list | — | Forward, call, withdraw |

## Teacher

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| مجموعاتي · My groups | groups | Teacher | table-responsive | 56 | 192–198 | Two rows fill a phone screen | Directory | — | Timetable, progress |
| قائمة المجموعة · Class roster | groups/:id | Teacher | table-responsive | 56 | not measured | Checkbox column always on; «Open» text link repeated 16 times | Directory | — | Progress, behaviour note |
| سجلاتي · My registers | registers | Teacher | table + state | 83–84 | 157 | Same scope text on every row | Day list | — | — |
| غياباتي · My absences | absences | Teacher | table + state | 60–61 | 134 | ISO date is the link | Day list | — | Withdraw |
| متابعة الحفظ · Class progress | groups/:id/progress | Teacher, office | progress-roster | 81 | not measured | Column labels repeated in each row; button on every row | Directory | — | Open report |
| بياناتي · My details (groups, availability) | me | Teacher | sched-rows | 45 | not measured | Bare text rows | Settings list | — | — |

## Family

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| الحضور · Attendance | attendance, child/:id/attendance | Guardian, student | table + state | 69–70 | not measured | Right shape on phones, no «absent only» view, no totals | Day list | — | — |
| كشف الحساب · Statement | statement | Guardian | shared table macro ×2 | 56 | not measured | Six columns become label soup on a phone | Directory | — | Receipt |
| سجلّ التسميع · Recitation log | family/progress/:id | Guardian, student | shared table macro | 56 | not measured | 42 rows at once, no paging | Day list | — | — |
| الغياب في الحصيلة · Absence in progress | …/progress/:id/absences | Guardian, student | progress-lines | 61 | not measured | Same facts as Attendance in another style | Day list | — | — |

## Operator

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| المدارس · Schools | ops/schools | Operator | ul.rows | not crawled | not crawled | No columns to compare schools | Directory | — | — |
| الأشخاص · School people | ops/people | Operator | ul.rows | not crawled | not crawled | Only page with previous / next | Directory | — | — |
| الاستخدام · Usage | ops/usage | Operator | shared table macro | not crawled | not crawled | None beyond number alignment | Directory | — | — |

## Account

| List | Route | Who | Built with today | Web | Phone | Problem | Becomes | On the row | In ⋯ |
|---|---|---|---|---|---|---|---|---|---|
| أجهزتي ورموز الوصول · Sessions and tokens | account | Everyone | bare ul.stack | not measured | not measured | Unstyled rows; token form uses an input class that has no styles | Settings list | — | Revoke |
