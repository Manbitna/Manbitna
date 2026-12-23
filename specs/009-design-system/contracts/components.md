# Component contract

**Feature**: 009-design-system | **Tokens**: [data-model.md](../data-model.md)

Every component below exists on both clients with the same anatomy, variants, states and wording.

- **Web**: an Askama macro in `crates/app/templates/components/` that outputs semantic HTML and
  works without JavaScript.
- **Android**: an `Mb*` composable in `ui/components/`.

The `/design` reference and the Android Showcase render every entry in every state.

## Conventions

**Colour roles.**
- `main`, `main_pressed`, `main_tint`, `main_text` and `second_ui` come from the school's palette.
  Outside a school they resolve to `ink`.
- Neutral and status tokens are from the data model.
- No component uses a colour literal.

**State vocabulary.** States are named the same everywhere:
- `rest`;
- `hover` (web, pointer only);
- `pressed`;
- `focus` (visible ring: 2 px `focus`, 2 px offset);
- `disabled`;
- `loading`;
- `error`;
- `selected`.

**Shape.**
- Controls have `radius.control` (6) and are 44 px high on the web, 48 dp on Android.
- Sheets, dialogs and panels have `radius.panel` (12). Chips and badges have `radius.pill`.
- Lines are 1 px. There are no shadows or gradients anywhere.

**Direction.**
- Everything is laid out with logical start/end. Start is the right edge in Arabic.
- Directional icons are mirrored (tokens `icons[].mirror`).
- Emails, phone numbers, IDs, codes, URLs and amounts with Latin currency codes are LTR
  isolates inside RTL text.

**Wording.**
- Buttons use the verbal noun: إرسال, حفظ, تأكيد الاطّلاع, إلغاء.
- No exclamation marks.
- Errors say what happened and what to do, without apology.
- Every string comes from the Fluent catalog.

**Digits and dates.** Numbers and dates follow the school setting (digit system, month names,
calendar). Columns of numbers use tabular figures.

**Accessibility baseline.**
- Every interactive element has an Arabic accessible name and role.
- Its state (selected, expanded, busy, invalid) is exposed.
- Its target is ≥ 44 px / 48 dp.
- Nothing is conveyed by colour alone.
- Content survives 200% text size.

**Per-client API notation.** Web macros are written `ui::name(args)`. With Askama 0.16 they are called as
`{% call group::name(...) %}{% endcall %}`, or as `{{ group::name(...) }}` where that compiles;
macros that wrap content (such as the bottom sheet) use `{% call() group::name(...) %}…{% endcall %}`. Android composables are `MbName(params)`. Parameters marked `?` are
optional.

---

## Actions

### 1. Button · زر

- **Use**: Starts an action. One primary button per screen region.
- **Anatomy**: label; optional start icon (20); optional spinner replacing the icon while busy.
- **Variants**:
  - `primary`: `main` fill, `on_main` text.
  - `secondary`: `bg` fill, 1 px `fg` border, `fg` text.
  - `quiet`: no fill, `main_text`, underline on hover/focus.
  - `danger`: `bg` fill, 1 px `absent` border, `absent` text. Becomes an `absent` fill only as the
    confirm button of a destructive dialog.
- **Sizes**: `default` (control height); `wide` (full width, `control_lg`, for phone footers).
- **States**:
  - `pressed`: `main_pressed` (primary) or `surface` (others).
  - `disabled`: `surface` fill, `stone` text, not focusable on Android, `aria-disabled` on the
    web when it must stay discoverable.
  - `loading`: spinner, label kept, `aria-busy=true`, ignores taps.
- **Behaviour**: Web forms disable the submitting button with `hx-disabled-elt` to prevent double
  submits.
- **Web**: `ui::button(label, variant="primary", type="button", icon?, size="default", busy=false)` → `<button class="btn" data-variant data-size>`.
- **Android**: `MbButton(text, onClick, variant = Primary, icon = null, size = Default, loading = false, enabled = true)`.

### 2. Icon button · زر أيقونة

- **Use**: Compact action in headers, rows and toolbars (close, more, search, back).
- **Anatomy**: icon (24) centred in a 44 px / 48 dp square; optional count badge (#25) at the
  top end.
- **Variants**: `plain` (`fg`); `on_main` (white, on school-coloured surfaces).
- **States**: `pressed` (`surface` circle); `focus`; `disabled` (`stone`).
- **Accessibility**: the accessible name is mandatory (e.g. "إغلاق", "المزيد"); the icon itself is
  hidden from screen readers.
- **Web**: `ui::icon_button(icon, label, href?)` → `<button>` or `<a>` with `aria-label`.
- **Android**: `MbIconButton(icon, contentDescription, onClick)`.

### 3. Link · رابط

- **Use**: Navigation inside running text or a quiet "see all".
- **Look**: `main_text`, underline 1 px with 4 px offset.
- **States**: `pressed`/`hover` (thicker underline); `focus`.
- **Web**: `<a>` with no wrapper. **Android**: `MbLink(text, onClick)` (an annotated string in
  running text).

## Inputs

### 4. Text field · حقل نصي

- **Use**: One line of text.
- **Anatomy**: label above (`caption`, `fg`); field (1 px `stone` border, `bg`); optional help
  text below (`small`, `fg2`); error message (#40).
- **Variants**:
  - `text`;
  - `ltr` (email, phone, ID, URL: forced LTR, `mono` for IDs, start-aligned to the left);
  - `number` (accepts Arabic-Indic digits and stores ASCII);
  - `amount` (number plus currency suffix from the school setting, tabular digits);
  - `time` (time of day for timetables, feature 003: native time input in 5-minute steps, LTR,
    tabular digits; the value is always `HH:MM`).
- **States**:
  - `focus`: 2 px `main` border.
  - `error`: 2 px `absent` border plus the message.
  - `disabled`: `surface` fill, `stone` text.
  - `readonly`: no border, `surface` fill.
- **Behaviour**:
  - Validation shows on submit, then live.
  - The label is never replaced by placeholder text.
- **Accessibility**: the label is linked to the field; the error is linked via
  `aria-describedby`; `aria-invalid` is set on error.
- **Web**: `ui::field(name, label, kind="text", value?, help?, error?, required=false)`.
- **Android**: `MbTextField(value, onValueChange, label, kind = Text, help = null, error = null)`.

### 5. Text area · نص متعدد الأسطر

- **Use**: Notices, replies, reasons.
- **Anatomy**: the same as the text field.
- **Behaviour**:
  - Grows from 3 to 8 lines, then scrolls.
  - An optional character counter (`caption`) appears at 80% of the limit.
  - Direction follows the content (`dir="auto"`), so a French reply reads LTR.
- **Web**: `ui::textarea(name, label, max?)`. **Android**: `MbTextArea(...)`.

### 6. One-time code input · رمز الدخول

- **Use**: The 6-digit email sign-in code (feature 001).
- **Anatomy**: label; six boxes (42×50) laid out LTR even in Arabic; resend link with countdown.
- **Behaviour**:
  - It is one input drawn as six boxes, so typing naturally moves on and backspace goes back.
  - Pasting fills all six boxes.
  - Arabic-Indic digits are accepted and converted.
  - The code submits automatically when complete.
  - The platform's SMS/email autofill hints are enabled.
- **States**:
  - `focus`: 2 px `main` on the current box.
  - `error`: all boxes `absent`, with "الرمز غير صحيح، بقيت 3 محاولات".
  - `locked`: disabled, with a message to request a new code.
- **Accessibility**: one logical field with the accessible name "رمز الدخول المكوّن من 6 أرقام".
- **Web**: `ui::code_input(name)`. It is a single `<input inputmode="numeric" autocomplete="one-time-code" maxlength="6">` styled as boxes, so there is no JS dependency.
- **Android**: `MbCodeInput(value, onValueChange, error = null)`.

### 7. Search field · بحث

- **Use**: Finding people, groups and notices.
- **Anatomy**: search icon at start; field; clear button at end when not empty.
- **Behaviour**:
  - Matches with and without vowel marks and letter variants (server side, constitution I).
  - Results update 250 ms after typing stops (`hx-trigger="input changed delay:250ms"`).
- **States**: the standard field states; a `loading` spinner replaces the search icon.
- **Web**: `ui::search(name, label, target)`. **Android**: `MbSearchField(query, onQueryChange, label)`.

### 8. Select · قائمة اختيار

- **Use**: One choice among more than four options (fewer: segmented control or radio group).
- **Anatomy**: a field showing the current value, with a chevron at the end.
- **Behaviour**:
  - Phone: opens a bottom sheet (#36) listing the options, with search above 10 options.
  - Desktop web: a native `<select>`.
- **States**: as text field; `open`.
- **Web**: `ui::select(name, label, options, value?)`. **Android**: `MbSelect(options, selected, onSelect, label)`.

### 9. Date picker · منتقي التاريخ

- **Use**: Dates for absences, terms, charges.
- **Anatomy**: field showing the formatted date; calendar sheet (phone) or popover (desktop).
- **Calendar view**:
  - Month title in the school's month-name style.
  - Weekday headers starting from the school's first teaching day.
  - The school's weekend days in `fg2` on `surface`.
  - Today ringed in `main`; the selected day filled `main`.
  - Hijri date under each Gregorian day when the school shows both.
- **Variants**: `date`, `range` (absences, terms).
- **Behaviour**: keyboard and swipe month navigation; typing a date in the field is allowed in
  the school's digit style.
- **Web**: `ui::date(name, label, value?, range=false)`. A native `<input type="date">` serves as
  the no-JS fallback; the calendar is a small island.
- **Android**: `MbDatePicker(value, onChange, range = false)`, custom (research R6).

### 10. Checkbox · مربع اختيار

- **Use**: Independent options, multi-select in lists.
- **Anatomy**: 20 px box with a 1 px `stone` border; label at start of the row.
- **States**: `checked` (`main` fill, white check); `indeterminate` (`main` fill, white dash);
  `focus`; `disabled`; `error`.
- **Target**: the whole row is the target.
- **Web**: native `<input type="checkbox">` styled with CSS. **Android**: `MbCheckbox(checked, onCheckedChange, label)`.

### 11. Radio group · اختيار واحد

- **Use**: One choice among 2 to 5 visible options.
- **Anatomy**: legend; rows with a 20 px circle (1 px `stone`) and a label.
- **States**: `selected` (6 px `main` dot inside a `main` ring); `focus`; `disabled`.
- **Web**: `<fieldset>` + native radios. **Android**: `MbRadioGroup(options, selected, onSelect, legend)`.

### 12. Switch · مفتاح تشغيل

- **Use**: Settings that apply immediately (push notifications, appearance).
- **Anatomy**: 44×24 track with a 20 px thumb; label at start.
- **States**:
  - `on`: `main` track, thumb at end.
  - `off`: `stone` track, thumb at start.
  - `focus`, `disabled`.
- **RTL**: the thumb's "on" position is the end (left in Arabic).
- **Web**: `<input type="checkbox" role="switch">`. **Android**: `MbSwitch(checked, onCheckedChange, label)`.

### 13. Segmented control · مفاتيح مجزّأة

- **Use**: 2 to 4 mutually exclusive views or filters (day/week, child A/child B).
- **Anatomy**: a 1 px `stone` outline split into equal segments.
- **States**: `selected` (`fg` fill, `bg` text; on the phone apps `main-tint` fill, `main-text` text, 028 FR-024); `pressed`; `focus`.
- **Web**: radio inputs styled as segments (`role="radiogroup"`). **Android**: `MbSegmented(options, selected, onSelect)`.

### 14. Attendance control · تسجيل الحضور

- **Use**: Marking one pupil in a register (feature 004). The most used control in the product.
- **Anatomy**: four equal segments, حاضر · غائب · متأخر · بعذر, each with its status shape icon
  (16) and word.
- **Unmarked**: all segments outlined, and the row shows a dashed status circle.
- **States**:
  - `selected`: the segment is filled with its status colour, with `on_status` text and icon.
  - `pressed`; `focus`.
  - `disabled`: register submitted and outside the correction window.
- **Behaviour**:
  - One tap sets a mark; tapping the selected mark again clears it back to unmarked.
  - It sits in a 56 dp row with the pupil's name at start.
  - A register-level action, "الباقون حاضرون", sets every unmarked row to present and is
    undoable via a toast (#34).
- **Accessibility**: radio-group semantics, named with the pupil's name, e.g. "أمين بن علي،
  الحضور: غائب".
- **Labels**: the four words come from the caller, so a school that renames its marks (004
  FR-013) shows its own words; shapes and colours never change.
- **Web**: `ui::attendance(student_id, name, mark?, legend, words)` (radios; the offline island
  queues changes).
- **Android**: `MbAttendanceControl(mark, onMark, enabled = true)`.

### 15. Branding picker · اختيار هوية المدرسة

- **Use**: School settings: choose a palette and a typeface (feature 001 FR-003).
- **Anatomy**:
  - A grid of palette tiles (icon in the palette's colours, Arabic name), 2 columns on a phone
    and 4 on desktop.
  - A segmented control for the typeface.
  - A live preview: school header, a primary button and a notice line.
- **Behaviour**: selection previews instantly; saving writes an audit entry. Retired palettes are
  not shown unless they are the current one.
- **States**: tile `selected` (2 px `fg` ring); `focus`.
- **Web**: `ui::branding_picker(current_palette, current_typeface)`. **Android**: `MbBrandingPicker(...)`.

## Navigation

### 16. School header · ترويسة المدرسة

- **Use**: The top of every in-school screen (FR-013 in 001).
- **Anatomy**:
  - At start, the school mark: the school's logo, or the Manbitna icon in the palette (#27).
  - The school name (`body_strong`, wraps to 2 lines, never cut mid-word).
  - The person's role and name (`small`, `fg2`).
  - At end, the context switcher trigger (chevron) and optional icon buttons.
- **Variants**: `full` (home screens), `compact` (inner screens: mark plus a short name).
- **Behaviour**: tapping the name or chevron opens the context switcher (#17).
- **Web**: `ui::school_header(school, membership)`. **Android**: `MbSchoolHeader(school, membership, onSwitch)`.

### 17. Context switcher · تبديل السياق

- **Use**: Moving between roles and schools (FR-014 in 001).
- **Anatomy**: a bottom sheet (phone) or popover (desktop) listing memberships. Each row shows
  the school mark, school name, role and person name. The current row is `selected`, with
  `main_tint` and a check.
- **Behaviour**:
  - Choosing a row switches context and returns to that role's home.
  - Account and sign-out links sit at the bottom, followed by the small Manbitna endorsement
    (the phone's place for it; on desktop it sits at the bottom of the side navigation, #20).
- **Web**: `ui::context_switcher(memberships, current)`. **Android**: `MbContextSwitcher(...)`.

### 18. Tabs · تبويبات

- **Use**: Switching views inside a screen (children of a guardian, sections of a record).
- **Anatomy**: a row of labels (`body`, `fg2`) over a 1 px `line`; the selected tab has `fg`
  text, weight 600 and a 2 px `main` underline.
- **Behaviour**:
  - Scrolls horizontally when there are too many tabs; never wraps to two lines.
  - The selected tab is scrolled into view.
- **Web**: `role="tablist"`, with links that reload the fragment via htmx. **Android**: `MbTabs(tabs, selected, onSelect)`.

### 19. Bottom tab bar · شريط التنقل السفلي

- **Use**: Primary navigation on phones (3 to 5 destinations per role).
- **Anatomy**: icon (24) above a label (`caption`); `line` top border; `bg` fill.
- **States**: `selected` (`fg` icon and label, 2 px `main` bar at the top edge of the item);
  others `fg2`. An optional count badge appears on an icon.
- **Layout**: respects the system navigation inset.
- **Web**: `<nav aria-label="التنقل">` (phone widths only). **Android**: `MbBottomBar(items, selected, onSelect)`.

### 20. Side navigation · القائمة الجانبية

- **Use**: Primary navigation on desktop web and tablets (≥ 600).
- **Anatomy**:
  - Sits at the start edge, 248 px wide, on a `surface` fill.
  - School header (compact) at the top.
  - Items are an icon and a label in 44 px rows.
  - Account, help and the Manbitna endorsement are at the bottom.
- **States**: `selected` (`bg` fill, `fg` text weight 600, 2 px `main` bar on the start edge);
  `hover` (`bg`).
- **Web**: `ui::side_nav(items, current)`. **Android tablet**: `MbNavigationRail(...)`.

### 21. Page header · رأس الصفحة

- **Use**: The title of inner screens.
- **Anatomy**: back icon button at start (mirrored); title (`title`, or `display` on home
  screens); optional subtitle (`small`, `fg2`); up to two actions at end (icon buttons, or one
  quiet button).
- **Behaviour**: sticky at the top, respecting the safe-area inset, with a 1 px `line` once
  content scrolls under it.
- **Web**: `ui::page_header(title, back?, actions?)`. **Android**: `MbTopBar(title, onBack, actions)`.

## Content

### 22. List row · سطر قائمة

- **Use**: Most lists: people, sessions, notices, charges.
- **Anatomy**:
  - At start: an optional leading element (avatar #26, status shape, school mark or time).
  - Primary text (`body_strong`) and an optional secondary line (`small`, `fg2`), each at most
    2 lines.
  - At end: an optional trailing element (value, chip, switch, chevron or quiet action).
- **Sizes**: 56 (one line), 72 (two lines); 1 px `line` divider inset from the start.
- **States**: `pressed` (`surface`); `selected` (`main_tint`); `focus`; `disabled`.
- **Behaviour**: the whole row is the target when it navigates; a trailing action is then a
  separate target of its own.
- **Web**: `ui::row(primary, secondary?, lead?, trail?, href?)`. **Android**: `MbListRow(...)`.

### 23. Section header · عنوان قسم

- **Use**: Group labels inside lists and pages ("الأفواج اليوم · 12").
- **Anatomy**: `caption`, `fg2`; optional count; optional quiet action at end ("عرض الكل").
- **Web**: `<h2 class="section-head">`. **Android**: `MbSectionHeader(text, action = null)`.

### 24. Status chip · وسم الحالة

- **Use**: Attendance status and workflow status (open, resolved, pending approval).
- **Anatomy**: pill; status shape icon (13) plus word; 1 px border and text in the status colour
  on `bg`.
- **Variants**: the attendance statuses (fixed colours); `neutral` (`fg2`) for workflow states
  such as مسودة or مغلق.
- **Rule**: never colour without the word. The `unmarked` chip draws its border and icon in
  `unmarked` (stone, a boundary colour) and its word in `fg2`, because stone is too light for text.
- **Web**: `ui::status(kind, label)`. **Android**: `MbStatusChip(kind, label)`.

### 25. Count badge · عدّاد

- **Use**: Unread counts on tabs, icons and inbox rows.
- **Anatomy**: pill, min 18 px, `main` fill with `on_main` `caption` digits; "99+" above 99. A dot
  variant (8 px, `second_ui`) marks something new without a count. (White digits on `second_ui`
  fail 4.5:1 for several palettes and in dark mode, so the count uses the main colour.)
- **Accessibility**: announced with its parent, e.g. "الرسائل، 3 غير مقروءة".
- **Web**: `ui::badge(count?)`. **Android**: `MbBadge(count = null)`.

### 26. Person avatar · صورة الشخص

- **Use**: People in lists and threads.
- **Anatomy**: a 32 or 40 circle with the person's initial in `fg2` on `surface`. School profiles
  can show an optional portrait under [024](../../024-profile-photos/spec.md).
- **Web**: `ui::avatar(name, size)`. **Android**: `MbAvatar(name, size)`.

### 27. Mark · الشعار

- **Use**: The Manbitna icon and the school identity.
- **Variants**:
  - `manbitna`: uncoloured, `ink`.
  - `school`: book in `main`, page lines in `second`; drawn in one colour (`main`) below 24 px.
  - `logo`: the school's uploaded logo, contained in a square.
  - `lockup_ar`, `lockup_lat`: icon plus wordmark (brand-assets rules).
- **Web**: `ui::mark(kind, size, school?)` (inline SVG `<use href="#mark">` with CSS variables for
  the two colours). **Android**: `MbMark(kind, size, palette = null)`.

### 28. Notice · إشعار

- **Use**: School and class notices (feature 005).
- **List item**:
  - Sender line (`small`, `fg2`) and title (`heading`), with an unread dot (`second_ui`) at start.
  - Class labels as neutral chips.
  - Time at end.
  - An "important" flag (`late` icon plus the word مهم); pinned notices are grouped at the top.
- **Detail**:
  - Sender, title and body (`body`, max width 680).
  - A correction note, if any ("عُدّل في …").
  - An acknowledgement block when one is requested: the primary button "تأكيد الاطّلاع" and the
    secondary "ردّ خاص". Once acknowledged, the block shows "اطّلعت في …" with a `present` check
    and no button.
- **States**: `unread`, `read`, `acknowledged`, `corrected`, `archived`.
- **Web**: `ui::notice_item(notice)`, `ui::notice(notice)`. **Android**: `MbNoticeItem`, `MbNotice`.

### 29. Message thread · محادثة خاصة

- **Use**: Private replies (feature 005).
- **Anatomy**:
  - Messages are blocks without bubbles or tails. The author's own messages sit on `main_tint`;
    others' on `surface`.
  - Each block shows the author name and role (`caption`, `fg2`) and the time.
  - The composer at the bottom is a text area (#5) with a send icon button (mirrored).
- **Behaviour**:
  - Each message's direction follows its content.
  - A send that fails offline stays with a "لم يُرسَل · إعادة المحاولة" line.
- **Web**: `ui::thread(messages)`, `ui::composer()`. **Android**: `MbThread`, `MbComposer`.

### 30. Details list · بيانات

- **Use**: Key–value facts on records (student, charge, receipt).
- **Anatomy**: rows of label (`small`, `fg2`) and value (`body`). Phone stacks label above value;
  desktop uses a 2-column grid. Values that are IDs, phones or emails are LTR isolates.
- **Web**: `<dl>`. **Android**: `MbDetails(rows)`.

### 31. Data table · جدول

- **Use**: Desktop office work: ledgers, rosters, receipts list (feature 006/007).
- **Anatomy**:
  - Header row (`caption`, `fg2`, `surface`); body rows of 44 px with 1 px `line`.
  - Numbers are end-aligned with tabular digits.
  - Optional selection checkbox at start; row actions at end.
- **Behaviour**:
  - Sortable headers show the sort direction icon and set `aria-sort`.
  - Sticky header.
  - Horizontal scroll inside its container on narrow screens.
  - Below 600 px, the same data renders as list rows (#22) instead (FR-028).
- **States**: row `hover` only when the row itself is actionable (a cell's link keeps its own hover), `selected` (`main_tint`); `loading` (skeleton rows); `empty` (#37).
- **Web**: `ui::table(columns, rows, sort?)`. **Android**: phones use `MbListRow`; tablets use `MbTable` (read-only in the pilot).

### 32. Printable document · مستند للطباعة

- **Use**: Receipts, statements, month-end outputs.
- **Anatomy**:
  - School mark and name at top start; document title and number at top end (LTR isolate).
  - Details list (#30), then a table with totals.
  - Footer with the school contact and the small Manbitna endorsement.
- **Rules**: light tokens only; 9 pt minimum text; 0.5 pt minimum lines; works in greyscale;
  A4 and A5; the reprint mark "نسخة" when reprinted (feature 006 FR-009).
- **Web**: `ui::document(kind, data)` with the print stylesheet. **Android**: opens the web
  document in the system print dialog (Android print framework); there is no separate layout.

## Feedback

### 33. Banner · تنبيه

- **Use**: Persistent page-level messages (offline, school suspended, quota reached).
- **Anatomy**: icon (status shape) at start, text (`small`), optional quiet action at end,
  optional close. 1 px border in the kind's colour on `bg`, with a 4 px start bar in the same
  colour.
- **Variants**: `info` (excused hue), `success` (present), `warning` (late), `error` (absent).
- **Web**: `ui::banner(kind, text, action?)` with `role="status"`, or `alert` for errors. **Android**: `MbBanner(...)`.

### 34. Toast · رسالة عابرة

- **Use**: Confirmation of a completed action ("أُرسل السجل"), with optional undo.
- **Anatomy**: `fg` fill, `bg` text, `radius.control`; at the bottom centre above the tab bar;
  one at a time.
- **Behaviour**:
  - Auto-hides after 4 s, or 8 s with an action.
  - Pauses on hover/focus.
  - Never carries the only copy of important information.
- **Web**: triggered by the `HX-Trigger: toast` response header, rendered in an
  `aria-live="polite"` region. **Android**: `MbToastHost`, a restyled snackbar host.

### 35. Dialog · نافذة تأكيد

- **Use**: Confirmations, and any end, revoke, reverse or correct action (FR-025).
- **Anatomy**:
  - `raised` fill, `radius.panel`, max width 440, over `scrim`.
  - Title (`title`) and body (`body`).
  - Optional reason text area (#5), required for record changes.
  - Actions at the bottom end: secondary إلغاء and the confirming button (primary, or danger
    fill for destructive actions).
- **Behaviour**:
  - The confirm button stays disabled until a reason of at least 3 characters is typed.
  - Escape or back cancels; focus is trapped inside and returns to the trigger on close.
- **Web**: native `<dialog>` via `ui::dialog(id, title, body, confirm, reason_required=false)`. **Android**: `MbDialog(...)`.

### 36. Bottom sheet · لوحة سفلية

- **Use**: Choices and short tasks on phones (select, context switcher, filters, cover options).
- **Anatomy**: `raised` fill, top corners `radius.panel`, a grab handle, an optional title, up to
  90% screen height, scrollable content, sticky footer actions.
- **Behaviour**: swipe down or back to close; it becomes a centred dialog on desktop web.
- **Web**: `<dialog class="sheet">`. **Android**: `MbBottomSheet(...)`.

### 37. Empty state · حالة فارغة

- **Use**: Any list or screen with nothing to show (FR-027).
- **Anatomy**:
  - The Manbitna icon outline (48, `stone`) or a relevant icon. (`line` is too faint to see.)
  - One line of text (`body`).
  - An optional second line (`small`, `fg2`).
  - An optional primary or quiet action.
- **Example**: "لا حصص لك اليوم" / "يظهر جدول الغد مساء اليوم."
- **Web**: `ui::empty(text, detail?, action?)`. **Android**: `MbEmptyState(...)`.

### 38. Loading · تحميل

- **Variants**:
  - `skeleton`: `surface` blocks in the shape of the content. Used for lists and tables; static
    when reduced motion is set, otherwise a subtle 1.2 s pulse.
  - `spinner`: 16/24 ring in `main`, inside buttons and fields only.
- **Rule**: no full-screen spinners. Pages render their frame immediately and fill sections as
  they load.
- **Web**: `ui::skeleton(kind, rows)`; `hx-indicator` for spinners. **Android**: `MbSkeleton`, `MbSpinner`.

### 39. Sync indicator · حالة المزامنة

- **Use**: Screens that work offline (the register, feature 004; FR-026).
- **States**:

  | State | Indicator | Text |
  |---|---|---|
  | `saved_local` | `late` clock icon | "محفوظ على الهاتف · سيُرسل عند الاتصال" |
  | `sending` | `spinner` | "جارٍ الإرسال" |
  | `sent` | `present` check | "وصل إلى المدرسة 08:42" |
  | `failed` | `absent` cross | "تعذّر الإرسال · إعادة المحاولة" |

- **Placement**: under the page header and next to the submit button; announced politely when
  it changes.
- **Web**: `ui::sync_state(state, text)`, where `text` is the full sentence from the catalog,
  including the time, so word order and digits follow the locale and school. **Android**: `MbSyncIndicator(state, time)`.

### 40. Field message · رسالة الحقل

- **Use**: Help and error text under inputs (#4–#15).
- **Variants**: `help` (`small`, `fg2`); `error` (`small`, `absent`, with the cross shape at
  start).
- **Rule**: an error says what is wrong and how to fix it: "أدخل بريدًا إلكترونيًا صحيحًا، مثل
  name@example.com".
- **Web**: rendered by the field macro, with an `id` linked through `aria-describedby`.
  **Android**: part of `MbTextField` and its siblings (`supportingText` semantics).

### 41. File picker · اختيار ملف

- **Use**: Choosing a file to upload, such as a roster import (feature 002) or a school logo
  (feature 001).
- **Anatomy**: label; a secondary button «اختيار ملف» and the chosen file's name (LTR isolate)
  with its size; help text listing the accepted types and the maximum size; error (#40).
- **States**: `rest`, `focus`, `chosen`, `error` (wrong type or too large, checked before upload
  and again by the server), `disabled`.
- **Accessibility**: a real `<input type="file">` with its label, so screen readers and keyboards
  work without the island.
- **Web**: `ui::file_picker(name, label, accept, help?)`. **Android**: `MbFilePicker(label, accept,
  onPicked)`, using the system document picker (or the Photo Picker for images).

### 42. Data view · عرض البيانات

- **Use**: Every list (feature 046).
- **Anatomy**: views with counts, one bar (search, filters, print, select on phones), filter chips,
  rows of one height (56 on the web, 72 on phones), footer; a selection bar while rows are selected.
  Full behaviour in `specs/046-data-views/contracts/README.md`.
- **States**: rows, filtered, selecting, empty, nothing matches, failed.
- **Web**: `dv::data_view(v)`. **Android** and **iPhone**: `MbDataView`.
