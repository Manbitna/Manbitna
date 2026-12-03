# Manbitna redesign: direction mockups (brief)

Manbitna (منبتنا) is an Arabic-first school operations app for small independent Islamic schools in
Algeria: directors, office staff, teachers and parents. The current web UI (screenshots in `today/`)
is a flat, monochrome, hairline-only system that reads like a wireframe. The founder has given carte
blanche: new colour, type, surfaces, components and information architecture. Fixed constraints:

- Arabic first, `lang="ar" dir="rtl"`. Layout mirrors properly (navigation on the right, chevrons
  point left = forward). Numbers, IDs, times stay legible (wrap Latin/digit runs in `<bdi>` or
  `dir="ltr"` spans where needed, e.g. `<bdi>13:30–14:30</bdi>`, `<bdi>D26-070</bdi>`).
- Each school picks its own colour; the design must show where the school colour lives (the demo
  school uses a single main colour of your choice in your direction; say which tokens would change
  per school).
- Attendance states are always colour + shape/icon + word: حاضر (present), غائب (absent),
  متأخر (late), بعذر (excused). Never colour alone.
- Tap targets ≥ 44px on phone. Body text ≥ 15px. Contrast WCAG AA.
- Fictional data only (use the data below). No emoji. No lorem ipsum.

## Output

One self-contained HTML file `direction-<letter>.html` in this folder (fonts from Google Fonts are
fine; no other external dependency except an icon set from cdnjs/jsdelivr/unpkg if you want one,
pinned to an exact version). The page shows, on a neutral grey canvas, three static screens of the
same direction side by side (wrapping on narrow windows):

1. **Director home, desktop** — a 1280×800 frame (scaled to fit with CSS `transform: scale()` or
   just laid out at that size; a horizontally scrolling canvas is fine).
2. **Teacher taking the register, phone** — a 390×844 frame.
3. **Parent viewing their child, phone** — a 390×844 frame.

Above the frames: the direction name in Arabic and English, a 2–3 line rationale (in English, plain
language), and a small token strip (main colours, type samples, radius, one button, one status chip
of each attendance state). Screens themselves are 100% Arabic.

Make each screen look like a finished, shippable product screen, not a wireframe. Real hierarchy,
real numbers, real states. Design the information architecture, not just the skin: decide what the
director should see first, what the teacher does in the fewest taps, what a parent cares about.

## Shared data (use these exact names)

School: **مدرسة النور النموذجية** (Al-Nour model school). Today: **الخميس 3 ديسمبر 2026**. School
week Sunday–Thursday. About 100 students (IDs D26-001…D26-099), 11 staff, 8 groups.

Director: **نبيلة حداد** — المديرة (female; use feminine forms: المديرة, not المدير).

Director home content:
- Today's sessions: العربية للمبتدئين <bdi>13:30–14:30</bdi> · المكتبة · أمينة بوزيد;
  العربية المتقدمة <bdi>14:45–15:45</bdi> · المكتبة · نادية حمدي. Morning classes for الأولى أ،
  الأولى ب، الثانية أ، الثانية ب، الثالثة أ already ran.
- Uncovered sessions: none (0).
- Registers not yet submitted this week: 28 (e.g. الأولى أ · 2 ديسمبر · <bdi>08:00–09:00</bdi>;
  الأولى ب · 2 ديسمبر; الثالثة أ · 2 ديسمبر · <bdi>10:30–11:30</bdi>; الثانية أ; الثانية ب).
- Today's attendance so far: 87 present, 6 absent, 3 late, 2 excused (of 98 expected).
- Enrolment requests waiting: 3 — بلال بن يحيى (D26-070, mother شيماء بن يحيى), رياض زيتوني
  (D26-072, mother رنا زيتوني, number not verified), وليد بن يحيى (D26-073, mother هاجر بن يحيى).
- Groups (name · enrolled/capacity · teacher): الأولى أ 16/20 أمينة بوزيد; الأولى ب 16/20 خالد بن
  صالح; الثانية أ 16/20 أمينة بوزيد; الثانية ب 16/20 هند راشدي; الثالثة أ 14/14 سعيد قدّور (full);
  العربية للمبتدئين 10/14 أمينة بوزيد; العربية المتقدمة 8/12 نادية حمدي; حلقة القرآن 12/16 رشيد زيتوني.
- Latest notice: «ستبدأ حصص يوم الأربعاء بعد التجمع الصباحي في القاعات» — إدارة المدرسة ·
  29 نوفمبر 2026 · <bdi>09:00</bdi> — read by 61 of 74 families.
- Tuition (if you show finance): this month collected 412 000 DA of 540 000 DA expected; 9 families
  overdue.
- Staff contracts ending soon: رشيد زيتوني (عرضي, ends 26 جوان 2027), رشيدة العمراني (خارجي,
  ends 27 مارس 2027).
- Director navigation (current): الرئيسية، صندوق رسائل المدرسة، اليوم، الطلاب، الموظفون، المجموعات،
  الجداول الأسبوعية، التقويم والبنية، الرسوم الدراسية، الأشخاص، إعدادات المدرسة. You may regroup
  and rename (e.g. fewer top-level entries with sections).

Teacher register:
- Teacher **أمينة بوزيد** (المعلّمة). Session: العربية للمبتدئين · المكتبة · today
  <bdi>13:30–14:30</bdi>. 10 pupils: أسماء بوزيد، أميرة بن علي، رنا بن يحيى، سلمى قادري، عمر
  مرابط، ليلى بن سالم، لينا حداد، محمد بلعيد، نبيل العربي، ياسين بوعلام.
- Show the register mid-way: 7 marked (5 present, 1 absent — نبيل العربي, 1 late — رنا بن يحيى),
  3 unmarked. A one-tap "mark the rest present" (الباقون حاضرون) and a submit action
  (إرسال السجل). Make marking fast (one tap per pupil for the common case).
- Teacher nav (current): الرئيسية، صندوق رسائل المدرسة، جدولي، بياناتي، مجموعاتي.

Parent child view:
- Parent **لينا عمراني** (وليّة الأمر), two children: **إلياس عمراني** (D26-001, الأولى أ, born
  28 أكتوبر 2019) and **سعاد عمراني** (الثانية ب). Viewing إلياس.
- Today: present, arrived on time (الحصة الأولى <bdi>08:00</bdi>). This week: 4 present, 1 late
  (الاثنين). Next session today: none left; tomorrow is the weekend (الجمعة).
- Sunday's timetable for الأولى أ: <bdi>08:00–09:00</bdi> العربية (أمينة بوزيد);
  <bdi>09:15–10:15</bdi> الرياضيات; <bdi>10:30–11:30</bdi> القرآن الكريم.
- Notice from the school (unread): «ستبدأ حصص يوم الأربعاء بعد التجمع الصباحي في القاعات».
- Tuition: December paid (8 000 DA, receipt R-2026-1203); January due 5 جانفي 2027.
- A way to switch to سعاد, to call/message the school, and to report an absence.
- Parent nav: keep it to 3–4 tabs; children are not tabs.

The persona switcher / "demo" chrome is out of scope for these screens: do not draw it.
