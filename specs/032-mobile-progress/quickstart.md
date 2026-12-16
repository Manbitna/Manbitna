# Try the mobile design

Open [the HTML file](../../design/mockups/032-mobile-progress/index.html) locally with the
repository fonts in place. No server or login is needed. Reload to restore the fictional
28 June 2026 snapshot. On desktop choose a device in the side panel. On narrow screens
use the role in the header. The fragments #report, #practice, #short and #android are
alternative starting points.

1. As وليّ الأمر, select the pupil and month. Open الحصيلة and compare the three results
   with the individual screens. Try another child, term or year. Preview a different unit,
   then change roles to verify the preview was local.
2. As المعلّم start with Yassine on خريطة التكرار. Tap the unit, choose مقطع من سورة
   with three verses, then choose a row and create a new assignment. Select الملك and
   verses 4–7, leave ungraded and press +5. Save, regroup into quarters and open the
   original assignment. Add the remaining five. Expect 112 / 130 and 16.83 / 20.
3. On خريطة الحفظ open a passage and follow the link to its repetition sheet. Return to
   the plan and open an existing lesson. Correct a mark to zero with a reason, then void it.
   Use the role menu to simulate disconnection before a form save and retry from the error.
4. Open the schoolwork section of الحصيلة. Add an exercise, mark a hand-in and withdraw
   with a reason. Edit feedback and goals. Check the three grades independently.
5. As الإدارة filter by unfinished practice, open a pupil and return through the name.
   Check the deduction control and absence of teaching actions. As التلميذ check the single
   read-only record. Print a report and earned certificate separately.
6. At 320 and 390 CSS pixels, use the four tabs below the pupil selector. Scroll to a
   passage. Open الرسائل in the global bar and choose العودة إلى المتابعة. Check that the
   same pupil, tab, period and row are visible. Try the teacher roster and the office menu.
   Global destinations are short previews. This example enables suggestions for teachers
   and office staff and shows two fictional unread messages.

## Verification

Desktop Chromium and WebKit walkthroughs exercised the four destinations at 320, 360, 390
and 430 CSS pixels, all seven unit choices, role switching, a failed save and retry, the
ten-repetition example, map switching, corrections, exercise and feedback actions, goals
and roster navigation. Both engines also verified the selected tab stays visible, the
global bar stays at the bottom, Messages returns to the same scroll position, and the office
menu works without a second bottom bar (SC-006). Chromium generated one A4 page each for a sample report and
certificate. These checks cover the prototype portions of SC-001–005.

The demo uses generated history and illustrative goals, awards and mastery. It simulates a
known failure before saving. It does not exercise server authorization, durable audit,
uncertain-write reconciliation or real authentication. Before release compare fixed data
against 029, verify revocations and tenant isolation, and test Android and iPhone on physical
devices including large type, screen readers, keyboards, print, appearance and system back.
