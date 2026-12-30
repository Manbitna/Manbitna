# Web routes — 029

All under `/s/{slug}/{role}`. Each handler re-checks access on read and write. POSTs use the
existing CSRF and redirect-after-post pattern; htmx requests get the fragment.

| Route | Roles | Does |
|---|---|---|
| `GET students/{student}/progress` | teacher, office, student | الحصيلة (`?period=month|term|year&on=`) |
| `GET students/{student}/progress/absences` | same | الغياب |
| `GET students/{student}/progress/memorization` | same | خريطة الحفظ (`?juz=&hizb=&unit=`), lesson plan |
| `GET students/{student}/progress/repetition` | same | خريطة التكرار |
| `GET family/progress`, `family/progress/{student}/…` | guardian | same four views for a linked child |
| `GET progress/sources` | any signed-in role | partial eighths and the licences of the two tables, linked from both maps |
| `POST students/{student}/progress/lessons` | assigned teacher | record or correct a lesson |
| `POST students/{student}/progress/lessons/{lesson}/void` | assigned teacher | void a lesson, with a reason |
| `POST students/{student}/progress/practice` | assigned teacher | add practice to a lesson |
| `POST students/{student}/progress/unit` | assigned teacher, office | set وحدة التعلّم |
| `POST students/{student}/progress/goals` | assigned teacher, office | targets |
| `POST students/{student}/progress/note` | assigned teacher | feedback and home activity |
| `GET groups/{group}/progress` | assigned teacher, office | roster (`?filter=&period=`) |
| `GET groups/{group}/recitation` | assigned teacher | class recitation sheet (`?date=`, default today) |
| `POST groups/{group}/recitation` | assigned teacher | save one pupil of the sheet (`student`, `id`, the lesson fields); `step=previous`, `next` or `other` changes the passage and saves nothing |
| `GET groups/{group}/exercises`, `POST …` | assigned teacher (read: office) | exercises and hand-ins |
| `GET students/{student}/progress/print` (guardian: `family/progress/{student}/print`) | all readers | one-pupil A4 report |
| `GET students/{student}/progress/certificates/{award}` | all readers | certificate, only if earned |
| `GET/POST office/progress-settings` | director, administrator | deduction |

A guardian’s display preview is the `unit` and `size` query parameters; they are never stored. Staff use the
same preview as the worked example before applying a unit. The maps take `hizb` (1 to 60) and `p`, a position
inside the selected passage. `progress?passage=from-to` opens the lesson form with a passage picked on a map.

`progress?group={group}` keeps the group a pupil's pages were opened from: the back button returns to it (FR-037).

On the sheet each pupil is a form. With htmx the answer is that pupil's row, refused rows included (422, 409); without
it a saved pupil redirects to the next one's anchor and a refusal is the whole page. `id` is made with the form, so
sending a form twice records one lesson (FR-035).
