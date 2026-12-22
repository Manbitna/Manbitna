# Validation: phone web against the apps (T056, T057)

Run on 2026-12-22 against `main` at d5b368ce, with the demo school on a local server, in Arabic RTL.
Android was a Pixel 8 emulator and iPhone an iPhone 17 simulator. All data is fictional. The
screenshots are not kept in the repository.

## What was captured

| Platform | Roles | Pages | Large text | 320 points |
|---|---|---|---|---|
| Phone web | all seven demo personas | home, School, Messages | 200%, all pages | all pages |
| Android | director, administrator, finance officer, teacher, guardian, student | home and every bar tab | 200% for some of them, see below | yes, density 540 |
| iPhone | director, administrator, finance officer, teacher, guardian, student | home for all; School and Messages for the director | accessibility-large: director and student | not checked, the simulator is 402 points wide |

The adult learner persona (the student role) was captured on phone web only. Android at 200% covered
the director, the guardian and the student; the run stopped before the other roles.

## Results

- The bar holds the same destinations on the three platforms for each role captured.
- Phone web: every page answered 200 with no sideways scroll at 390 points, 320 points and 200% text.
  At 200% the teacher's five tabs wrap onto two rows, which 015 FR-023 asks for.

## Open findings (SC-006 is not met on the apps)

1. iPhone, accessibility-large: the director's home, School and Messages are wider than the screen and
   both edges are cut off. The student home fits.
2. Android, 200%: the «المدرسة» bar label breaks in the middle of the word.
3. Android: the finance officer's home has no fees block. iPhone shows it.
4. A student's last tab reads «رسائل المدرسة» on Android and «الرسائل» on iPhone and phone web.
5. The tuition favourite reads «الرسوم الدراسية» on phone web and «متابعة الرسوم» on the apps.

## Worker cost (T057)

Database statements per request, counted in the PostgreSQL log on the local demo server:

| Role | Home | School | Unread badge |
|---|---|---|---|
| Director | 18 | 5 | 6 |
| Administrator | 16 | 5 | 6 |
| Teacher | 9 | 5 | 6 |
| Finance officer | 6 | 5 | 6 |

All are under the limit of 50 subrequests, even if each statement counted as one. CPU time is not
measured: it needs the staging Worker.
