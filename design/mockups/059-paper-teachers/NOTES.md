# 059 · Teachers on paper: mockup notes

Status: **approved, founder, round 3 (2026-12-29)**. Specified in
[059](../../../specs/059-paper-teachers/spec.md); where the two differ, the spec wins.

## Decided, founder, after round 3 (2026-12-29): the code

- The code is a link: any camera opens the sheet, in the app or the browser.
- It opens where work is left, and says first when a sheet is replaced, entered or misses a page.
- «استلام الأوراق»: scan the returned pile, see what is missing.
- Slips and requests carry the teacher's name and a code for their form.

## Decided, founder, round 3 (2026-12-29)

- Approved. Three words on paper only; the app keeps the mark out of 20.

## Decided, founder, round 1 (2026-12-29)

- Handwritten parts are typed by the direction. Everything else becomes circles to cross.
- Corner marks go on the sheets from the first version.
- Reading a sheet from a photo is designed and specified with this feature, but not planned or built now.
- The process needs a better name than «الأوراق». Proposed: «المتابعة الورقية»; one page stays «ورقة».

A teacher who does not use the app fills printed sheets by hand. The direction prints them, collects
them and enters them in the teacher's name.

Open `index.html` over HTTP from the repo root. `overview.png` is the whole page. `sheets.pdf` holds the
nine blank sheets in A4, to print and try with a real teacher. `build.py` adds the new parts to pages
captured from the demo school (director); `sheets.py` draws the sheets in the shipped document style.
All people are fictional: سعيد قدّور (الثالثة أ) and رشيد زيتوني (حلقة القرآن), who have no account in the demo.

058 is taken by office records on another branch, so this is 059.

## Decided, founder, round 2 (2026-12-29)

- Circles are empty. The column heading says what each position means, on every sheet.
- No row of numbers for memorisation. Drawn instead: the product's own three words, متقن / محفوظ / يحتاج
  مراجعة (states of 029 FR-006).

## Found while answering the founder: pupils without a learning unit

`progress::preference` falls back to one page (029 FR-017) and no screen says that it was never chosen. A
teacher who never opens the app never sets it, so every suggested passage would be a page, starting from
the wrong place. Drawn: a start sheet (ورقة البداية), a group-wide setting with exceptions, and no
suggested passage until it is set. The same gap exists for app teachers, so 029 FR-017 needs amending:
"not set" must be visible, and صفحة must stop being a silent default.

## Inventory

The full table is section 1 of `index.html`. In short:

| Sheet | Teacher actions | Direction can enter it today |
|---|---|---|
| ورقة الحضور, weekly per group | take the register, correct a mark (004) | yes, one session at a time |
| ورقة الحفظ والتكرار, per Qur'an session | recitation, repetitions assigned and done, corrections (029) | **no** |
| ورقة البداية, once per Qur'an group | learning unit (029), starting passage (new) | unit yes, pupil by pupil |
| ورقة التمارين, weekly per group | new exercises, hand-ins, withdrawal (029) | **no** |
| ورقة آخر الفصل, per group and term | term note, home activity (029) | **no** |
| same sheet | goals (029) | yes |
| قسيمة ملاحظة سلوك | behaviour note (040) | director only, as her own note |
| طلب إلى الإدارة | absence (004), extra session (039), cancelled session (038), announcement to guardians (005), suggestion (030) | yes, except the suggestion, which needs no entry |
| أوقات التفرّغ, per term | availability (003) | yes |
| برنامج الأسبوع | nothing to fill: week, changes, announcements, what to return | no |

No paper form: card scanning, live voice, chat, guardians' private replies, calls, the cover desk,
notifications, account settings.

## Screens drawn

- Web: المتابعة الورقية list, print the week, enter a sheet, home card, entry of attendance, recitation,
  exercises and end of term, review before sending, behaviour note, teacher page, register source line.
- Android and iPhone: list, print, scan the sheet, attendance for one day, recitation pupil by pupil.
- Later stage, both phones: photograph the sheet, missing corners, check attendance, check recitation.

Not drawn: exercises and end of term on phones, empty lists, a sheet already entered, dark mode, a group
of more than 16 pupils (a second page, with its own code and corners), the administrator's view (same pages, no behaviour note).

## Entry points

- «اليوم» gets a tab «المتابعة الورقية», for the director and the administrator (051 has the table of places).
- Home card while sheets wait. Print button on the teacher's page.
- Phones: the same tab, and the camera of «المسح», which must tell a sheet from a student card.

## What the product already gives

- Server PDFs with the school's letterhead (045), the data view (046), the QR scanner (020).
- Office writing of registers, absences, extra sessions, cancellations and availability.
- The register already stores who submitted it, separately from the teacher.

## Open product questions (recommended answer drawn)

1. Attendance entered daily or weekly? Daily, on one weekly sheet that goes back to the teacher. Weekly
   entry would tell families about an absence days late.
2. Absence alert for a late entry? Yes on the same day. For older days, on the child's page only.
3. Does an empty box mean present? Only in a column where the teacher crossed the last row. Otherwise the register
   is missing.
4. Who enters? Director and administrator. Behaviour notes stay with the director (040). This amends
   029 FR-022.
5. Whose record is it? The teacher's, with who entered it and the sheet number kept beside it. Families
   see the teacher's name only.
6. Only for teachers set to paper? No. The setting chooses what is printed and stops late reminders to
   that teacher; the office may enter a sheet for any teacher.
7. A number and code on each sheet? Yes. It needs a small record per printed sheet: kind, teacher,
   group, period, who printed it, when it was entered.
8. Is «المتابعة الورقية» the right name? Yes. Alternatives: «كشوف المعلّمين», «السجلات الورقية».
9. Three words on paper instead of a mark out of 20? Yes, saved as 20, 16 and 10 so that averages (029
   FR-012) still work; the school confirms the numbers. An exact mark can still be typed. Using the words for
   app teachers too is a separate change to 029. Errors and prompts leave the paper; 029 FR-012 already treats them as context only. Without them a passage is
   "needs revision" from its mark alone.
10. Ready-made choices for the term note? Yes. The nine drawn are examples; the school chooses its own.
    New idea for 029 FR-028: the choices are stored as the sentence the family reads.
11. Keep the photo? No. It is read on the phone and discarded.

## Reading a sheet from a photo (later stage)

- The code gives the sheet, so the phone knows where each circle is. The four corner marks let it
  straighten the photo. A circle counts as crossed when it holds enough ink. No text recognition.
- It runs on the phone, the same way on Android and iPhone. The photo is never sent or kept.
- It only fills the entry screen. A faint mark, two marks for one pupil or an empty last row must be settled by
  a person, and nothing is saved or sent before they confirm.
- Handwriting is shown as a piece of the photo for the person to type.
- The layout of each kind of sheet needs a version number in its code, so an old sheet still reads after
  the layout changes. This has to exist from the first version.
- Accuracy is unproven. Try it on sheets filled by real teachers before planning: pens, cheap printers,
  folded paper, black and white copies.
- On the web there is no camera flow. A scanned PDF from the office copier could come later.

## To put in the spec

- Policy: an "on behalf of" write for 029 records, allowed only for a teacher assigned to that group on
  the date (029 FR-021), checked at each write. Amend 029 FR-022, 040 (author) and the 051 table.
- Access tests: other school, teacher not assigned, ended assignment, finance officer, a teacher trying
  to write for a colleague, a sheet code opened by someone without access.
- The code on the sheet holds no name and grants nothing by itself.
- Printed sheets carry pupils' names: audit the print, as 045 does. No phone numbers, no health details.
- Corrections stay new records with a reason (constitution IV).
- 045 budget: one weekly PDF for all teachers is one render; split it when a school has many.
- 10 ms and 50 subrequests: a recitation sheet saves up to 30 lines in one request.
- Notifications: none new for the direction beyond the home card; existing family alerts follow question 2.
- Demo seed: two teachers on paper, sheets in each state. No new way of sending anything.
- Android and iPhone together; MCP: list sheets, enter on behalf.
- Arabic review of the sheets by the school, ideally by filling `sheets.pdf` with one of these teachers.
