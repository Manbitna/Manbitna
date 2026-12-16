# Progress on a phone

[Open the interactive design](../../design/mockups/032-mobile-progress/index.html) · [029 web rules](../029-student-progress/spec.md)

## Reading the design

The desktop frame switches between iPhone and Android proportions. On a phone the frame
disappears. Use the role in the school header to try another perspective or simulate a failed
save. The switcher and fictional membership list belong to the walkthrough. In the apps, use
the existing authenticated membership and school switcher.

The web report opens as الحصيلة in the native pupil profile. The walkthrough starts on
خريطة الحفظ so reviewers can compare the map with the web version immediately. Families
enter from a linked child, pupils from their own profile and staff from a group. Staff can
return through the pupil name. Back restores the caller, including a filtered roster.

## Paired screen inventory

Every row applies to both Compose and SwiftUI. Reuse 017 navigation and the Waha type,
colour and spacing tokens. Keep the native role shell in place, including the bottom safe area.
Guardians and students retain الرئيسية، الحضور، الأسبوع، الرسائل. Teachers retain
الرئيسية، السجلات، الرسائل. Append suggestions only when permitted. Office roles retain the
navigation drawer. Preserve the unread badge and the entry destination while viewing progress.

Immediately below the pupil selector, show الحصيلة، الغياب، خريطة الحفظ، خريطة التكرار
in a single RTL row. Use a raised selected tab and announce selection. Scroll the row horizontally
when required, keeping the active tab in view. Pin it above the content during vertical scroll.
Keep period and unit controls below it. The roster has no pupil tabs. A global destination
opens in the role shell. Back restores the authorized progress view and scroll position.

| Surface | Reading order and action | Operations to cover in the native contract |
| --- | --- | --- |
| Group | Group, period, filter, pupil cards with unit and three independent results. Choose a pupil. | Read authorized roster and filters, read or revise office absence deduction. |
| الحصيلة | Pupil, print, period, three linked figures, term feedback, home activity, details and comparison. Expand recognition or schoolwork. | Read report and previous interval, set goals or feedback, request print for this pupil or earned award. |
| الغياب | Period, excused and unexcused counts, calculation and dated released absences. Zero absences and no register are distinct. | Read released attendance and school policy. Only office may change the deduction. |
| خريطة الحفظ | Current date, unit, emerald rosette and legend, juz, hizb, subtotal and passage rows. خطة اليوم jumps to the plan and history. | Read current coverage, interval details, plan and lesson history. Record, correct or void a lesson with the authorized teacher. |
| خريطة التكرار | Period, unit, blue rosette, legend and same passage order. التالي opens unfinished work. Show a completed state when none remains. | Read assignments, credited and raw repetitions. Add practice against an existing assignment or create a new one. |
| وحدة التعلّم | Pupil, scope, seven radio choices, optional verse count and short-surah shortcut, worked example and confirmation. | Read preference, save a staff change or clear a guardian’s temporary preview. |
| Schoolwork | Counts by subject, due dates and missing submissions. A teacher can create, receive or withdraw with a reason. | Read exercises and receipts, create or withdraw an exercise, append a hand-in. |

### Two maps, one location

Keep the original web landscape and gold selection. Tap a sector or use the named juz
selector and previous/next buttons. Choose one of its two hizb, then a row. The passage
sheet links directly to the other map for the same passage. Returning from a sheet restores
that row. On changing units anchor on the first covered verse, retaining the original
interval in history. An overview switch keeps the diagram in view.

For example, choose مقطع من سورة, a default of three verses, then adjust the lesson to
الملك 4–7. Record five repetitions of ten without a mark. Change to ربع حزب. The original
assignment still says الملك 4–7 and has five remaining. Recording those five adds five to
credited repetitions and leaves الحفظ untouched. Whole surahs, pages, an eighth, a half
and a whole hizb follow the same rule. Use 029’s Warsh references and source notices.

### Interaction and recovery

- Short choices use a sheet. Expand long forms above the keyboard with a persistent accessible
  close action and a reachable save button. Use a modal sheet on Android and a sheet with
  suitable detents on iPhone. System back, swipe dismissal and close share the draft guard.
- Preserve the original date and reference on corrections. Require a reason for correction
  or void. Show the previous confirmed result until the server confirms the new one.
- Announce loading and keep controls disabled until authorized data arrives. Explain an empty
  interval and offer another period. For a failed load show retry. For invalid input focus the
  first error. During save disable resubmission. On timeout reconcile the operation before
  retrying. On access loss clear the draft and return to the permitted parent screen.
- Read out the map total, selected division, state and passage text. Hide decorative paths.
  Provide an equivalent list for each sector. Reflow controls and long names when text grows.
  Use logical direction for navigation icons and preserve the order of numbers in a ratio.
- Print through the system sheet after a fresh access check. Omit the roster, app controls,
  drafts, private correction reasons and all other pupils. Cancel returns to the same report.
