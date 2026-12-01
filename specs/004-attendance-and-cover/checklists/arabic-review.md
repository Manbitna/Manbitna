# Arabic & RTL review record: 004 Attendance and teacher cover (T156, V34)

## Automated Arabic, RTL and bidi audit (completed)

- **Locale completeness (`cargo run -p i18n-export -- --check`)**: PASS — all 004 keys (`absence-*`, `cover-*`, `register-*`, `outstanding-*`, `correction-*`, `release-*`, `family-attendance-*`, `contact-*`, `attendance-*`) are present in `locales/ar.ftl`, `locales/fr.ftl`, and `locales/en.ftl` and exported to Android `values/strings.xml`, `values-fr/strings.xml`, and `values-en/strings.xml`.
- **Zero hard-coded user-facing strings**: all Askama templates under `crates/app/templates/attendance/` and Android screens under `absence/`, `cover/`, `attendance/`, `followup/`, `family/`, and `admin/attendance/` resolve copy through Fluent / `stringResource`.
- **RTL layout & logical CSS (`tests/e2e/attendance-rtl.spec.ts`)**: PASS on desktop (1280×900) and phone (Pixel 7) in both fixture schools:
  - Sidr (`ar`, `dir="rtl"`, Readex Pro, Western digits, Maghreb months, daily mode)
  - Nour (`ar`, `dir="rtl"`, Rubik, Arabic-Indic digits, Mashreq months, per-session mode)
  - Zero horizontal overflow (`scrollWidth <= clientWidth + 1`) across all 004 routes.
  - Logical CSS properties (`inline-size`, `block-size`, `padding-inline`, `border-block-end`, `inset-block-end`, `text-align: start`) used throughout `static/css/components/register.css`.
  - Phone numbers, datetimes, and emails wrapped in `<bdi>` / `dir="ltr"` where required.
- **Privacy hint on absence reason**: verified present (`absence-reason-hint` reminding teachers not to enter medical details) on both teacher and office absence forms.
- **Notification outbox texts**: 004 writes structured `attendance_outbox` event kinds (`absence.reported`, `absence.confirmed`, `absence.withdrawn`, `cover.decided`, `register.reminder`, `attendance.visible`); user-facing notification templates are owned by feature 005 and will be reviewed together with 005.

## Human Arabic-speaking school-user review (V34)

**Status: PENDING HUMAN REVIEW**

Requires an Arabic-speaking school staff member (director/coordinator/teacher) to walk through:
1. Teacher absence reporting, overlap refusal, and cover desk wording on web and Android.
2. Daily (Sidr) vs per-session (Nour) register wording, offline sync indicator states, and correction reasons.
3. Absent pupils call sheet, guardian attendance view, and the `"عُدِّل"` indicator.
4. Notification wording jointly with feature 005.
