# Quickstart: check Teachers on paper, stage 1

Needs Postgres 17 and Chrome. Fictional demo school only. `DATABASE_URL_OWNER` points at the local database.

```bash
MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1 cargo run -p devserver --features demo
```

Compare each screen with the [mockups](../../design/mockups/059-paper-teachers/index.html). As the director:

1. **Way of working**: open خالد بن صالح, choose «المتابعة الورقية». He appears in the print dialog.
2. **Print**: اليوم, المتابعة الورقية, print the week. One PDF, one file per teacher; circles are empty, corner
   marks and codes are on numbered sheets only. Print it in black and white and read it at arm's length.
3. **Attendance**: enter today's column of a sheet from the keyboard. Without the last row it is refused. With it,
   the review names the absent pupils; the register then shows its source line. A guardian of an absent pupil has
   an alert in the demo mailbox.
4. **Late**: enter yesterday's column. The review says families are not alerted; the child's page shows the
   absence and the mailbox has nothing new.
5. **Recitation**: grade three pupils, ask for more repetitions than owed for one. The mistake is named and
   nothing typed is lost. Fix and save: progress shows the words, and the average uses 20, 16 or 10.
6. **Unit not set**: the flagged pupil has no suggested passage on the sheet, the map or the group page. Set the
   whole group; only that pupil changes.
7. **Exercises, end of term**: save, then read the pupil's report as the guardian.
8. **Behaviour slip**: enter one for a teacher. The guardian sees the teacher's name.
9. **Roles**: as an administrator there is no behaviour slip. As a teacher, finance officer or guardian the tab
   and every address are refused. Another school's code is unknown.
10. **Phones**: on Android and iPhone, scan a sheet, send one day, enter one recitation. A student card still
    works in the same scanner.
11. **Codes**: scan a sheet with the phone's own camera, signed out, without the app, then with it. It lands on
    today's column. A parent's account learns nothing. Change one character of the link: not found.
12. **Check-in**: scan three of four sheets, one of them twice. Three are in, the fourth is named with its teacher.
    Undo one. Enter one: it is expected again the next day.
13. **Slips**: scan a behaviour slip and a request: each form opens with the teacher. As an administrator the slip
    is refused.
14. **Same words everywhere**: the assistant lists the sheets and previews an attendance.

Automated:

```bash
cargo test -p domain paper
MANBITNA_REQUIRE_DB=1 cargo test -p access-tests --test access -- paper:: progress:: request_context:: demo_functions:: demo_template::
cargo test -p app --test paper --test progress --test behaviour_notes_api
cargo test -p app --features demo --test demo_mailbox
cargo run -p i18n-export && cargo test -p i18n
cargo run -p tokens -- parity
```

On the staging Worker, before rollout: CPU of a 30-page print, of a 35-pupil recitation save and of the list.

Print the sheets on an ordinary printer, photocopy one, and scan 20 of them (SC-012).

With the school: one teacher who never used the product fills `sheets.pdf`; time the entry (SC-001, SC-002).
