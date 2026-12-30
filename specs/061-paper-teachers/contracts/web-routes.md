# Web routes

Under `/s/{slug}/{role}/`, for the director and administrators (`ManagePaper`), checked on every request. Forms
work without JavaScript. Every address of another school answers as if it did not exist.

| Route | Does |
|---|---|
| `GET paper` | the list: views `waiting` (default), `not_returned`, `unprinted`, `entered`; `q`, `teacher`, `kind` |
| `GET paper/print?week=&teacher=` | the print dialog, with the page count |
| `POST paper/print` | creates or reuses the sheets, then the PDF, or the batches page above 30 pages |
| `POST paper/sheets/{id}/print` | prints one sheet again |
| `POST paper/sheets` | creates one sheet to enter without printing, then opens it |
| `GET /p/{payload}` | on the school's address, outside the role paths: opens a code (research R17) |
| `GET paper/enter?number=&teacher=&form=` | the «إدخال ورقة» dialog; a known number or code redirects to its sheet |
| `GET`, `POST paper/check-in` | «استلام الأوراق»: camera on a phone, number or code field on a computer |
| `POST paper/sheets/{id}/undo-return` | undoes a check-in |
| `GET paper/sheets/{id}` | the entry screen of its kind; a replaced sheet leads to the new one |
| `POST paper/sheets/{id}/attendance/review` | the exceptions, the number present, whether families are alerted |
| `POST paper/sheets/{id}/attendance` | sends one session |
| `POST paper/sheets/{id}` | saves recitation, start, exercises or term |
| `POST paper/sheets/{id}/group-unit` | one unit for pupils without any |
| `POST paper/sheets/{id}/finish` | closes a sheet with nothing more to enter |
| `POST office/staff/{id}/work` | the way of working |
| `GET`, `POST admin/paper-choices` | the nine ready-made choices |

Changed pages:

- `office/scan`: a `/p/` link of this school redirects to its sheet or form.
- `behaviour-notes/new`: `written_by`, director only; the teachers offered are those who reach the pupil.
- `absences`, extra session, cancel and announcement forms: `teacher=` presets the teacher, where not already so.
- `office/staff/{id}`: way of working and a print button.
- Register, recitation, exercise and note details: the source line, office only.
- Progress pages: "unit not set", and one action for the whole group (`groups/{id}/progress`), also for teachers.
- Office home: one card while sheets are waiting.
- Places (051): tab `paper` in `today`, before `release`; row `paper-choices` in `place-group-rules`.

An availability sheet opens the existing availability form of the teacher's page.
