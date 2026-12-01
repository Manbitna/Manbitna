# Manual screen-reader checklist: 009 Design system and brand

**Purpose**: The per-release manual pass of research R8 and quickstart D9 (FR-031, SC-004). The
automatic suites prove that every control has a name, role and target; only a person with a
screen reader can prove that the spoken result is right in Arabic. Run it once per release,
before the Android and web builds are tagged, and record the result in `validation.md` (T085).

**Scope**: the attendance register and one notice, on Android with TalkBack in Arabic, and on the
web with NVDA (Windows) or VoiceOver (macOS or iOS). Fictional data only: the pupils and the
school come from `/design` and the Showcase, never from a real school.

**Reading the results**: tick a box when what is spoken matches the "Expected" text. Different
word order or a different synonym is acceptable when the meaning is the same; a missing name,
role or state, English words, or a wrong order is a failure. Write the failure under **Findings**.

## Setup

### Android (TalkBack)

- [ ] A phone or emulator with Android 8 or later, system language Arabic, TalkBack on, speech rate
      at a comfortable level, the Arabic voice installed.
- [ ] The debug Showcase installed (`ShowcaseActivity`), palette `sidr`, typeface `readex_pro`,
      then repeated once with `nour` and `rubik`.
- [ ] Display size and font size at their defaults for the first pass; at the largest font size for
      the last item of each section.

### Web (NVDA or VoiceOver)

- [ ] NVDA with Firefox or Chrome (Windows), or VoiceOver with Safari (macOS: Cmd+F5; iOS: Settings,
      Accessibility). Speech language Arabic.
- [ ] `cargo run -p devserver`, then `/design/components/attendance` and
      `/design/components/messages` with `?palette=sidr&typeface=readex_pro`.
- [ ] Browser window at full width, then at 200% zoom for the last item of each section.

## 1. The register (attendance control, component 14)

Open the register sample. Swipe right (TalkBack) or press Tab and the arrow keys (web) from the
top of the page. Expected for the row of a pupil with no mark yet, using the fictional pupil
"أمين بن علي":

- [ ] **Group name.** Focus on the row announces the pupil and the current state, for example
      "أمين بن علي، الحضور: لم يُسجَّل" (Android: the group's content description; web: the
      fieldset legend). The pupil's name is spoken once, not twice.
- [ ] **Each mark is a radio button.** Moving into the group announces each segment with its word,
      its role and its state, for example "حاضر، زر اختيار، غير محدد، 1 من 4" and, after a mark is
      set, "غائب، زر اختيار، محدد". The word is the Arabic word on screen (حاضر، غائب، متأخر،
      بعذر), not a shape name.
- [ ] **Shapes are silent.** The check, cross, clock and circle icons are not announced as separate
      stops (they are decorative; the word carries the meaning).
- [ ] **Setting a mark.** Double-tap (TalkBack) or Space (web) on "غائب" announces the new state,
      "غائب، محدد", and the row's group name then reads "أمين بن علي، الحضور: غائب".
- [ ] **Clearing a mark.** Activating the selected mark again announces that it is no longer
      selected, and the row returns to "الحضور: لم يُسجَّل".
- [ ] **Closed register.** A pupil in a submitted register reads as unavailable
      ("غير متاح" / "dimmed" in the Arabic voice), and no mark can be changed.
- [ ] **Register action.** "الباقون حاضرون" is announced as a button. After activating it, the toast
      "سُجّل الباقون حاضرين" is announced without moving focus, and the "تراجع" action is
      reachable by the next swipe or Tab.
- [ ] **Order.** The reading order follows the visual order, start to end (right to left), top to
      bottom. Nothing is read twice, nothing is skipped.
- [ ] **Largest text.** At the largest font size (Android) or 200% zoom (web) each segment is still
      announced with its word, and no segment is hidden behind another.

## 2. A notice (component 28)

Open the notice list, then an unread notice that asks for an acknowledgement.

- [ ] **List item.** Each item is one stop that reads the sender, the title and the time, for
      example "إدارة المدرسة، تعديل موعد اجتماع أولياء الأمور، قبل ساعة". An unread notice says
      "غير مقروء" first. An important notice says "مهم" and a pinned one says "مثبّت". The
      coloured dot is not announced on its own.
- [ ] **Class labels.** Class chips ("الصف الأول أ") are read as plain text, in order.
- [ ] **Notice page.** The title is announced as a heading (level 1 on the web; "عنوان" on Android),
      before the body. The body paragraphs are read in order; a French or English sentence inside
      an Arabic paragraph is read with the right voice or at least not letter by letter.
- [ ] **Correction.** A corrected notice announces "عُدّل في ..." after the title, before the body.
- [ ] **Acknowledgement.** "تأكيد الاطّلاع" is announced as a button; "ردّ خاص" as a link or
      button. After acknowledging, the block announces "اطّلعت في ..." as a status (live region),
      and no button remains.
- [ ] **Dates and numbers.** Times and counts are spoken in the digit system of the school (Western
      for Sidr, Arabic-Indic for Nour). Phone numbers and references are read in order, left to
      right ("+213 555 ..." not reversed). Check this once with the `nour` sample, where the
      digits are Arabic-Indic.
- [ ] **Back.** The back control is announced "رجوع" (not "back" or a glyph name), and moves to the
      list.

## 3. Navigation and common controls (spot check)

- [ ] **Tab bar.** The bottom tab bar announces each destination with its state, "الرسائل، 3 غير
      مقروءة، تبويب 4 من 5" and marks the current one as selected.
- [ ] **Context switcher.** The school header announces "تبديل الحساب" and opens a dialog that
      traps focus, announces its title, marks the current membership ("الحالي"), and returns focus
      to the header when closed.
- [ ] **Dialog with a required reason.** The confirm button announces that it is unavailable until a
      reason is entered; the reason field is announced with its label and as required.
- [ ] **Field errors.** An invalid field announces its label, "غير صالح" and the error text
      together, and the error is announced when it appears.
- [ ] **Toast.** A toast is announced once, politely, and does not steal focus.
- [ ] **Skip link (web).** The first Tab stop is "انتقل إلى المحتوى" and it moves focus to the main
      content.

## 4. Web only: NVDA or VoiceOver extras

- [ ] **Landmarks.** The landmark list (NVDA: D; VoiceOver rotor, Landmarks) shows one main region
      and the navigation regions with distinct Arabic names. No duplicate unnamed landmarks.
- [ ] **Headings.** The heading list (NVDA: H; VoiceOver rotor, Headings) forms a sensible outline
      with no skipped levels.
- [ ] **Forms mode.** In the inputs page, each field announces its label, type and state; the
      one-time code field is announced as one field named "رمز الدخول المكوّن من 6 أرقام", not
      six; the search field is announced as a search box.
- [ ] **Data table.** On a wide screen the table announces its caption, column headers and the sort
      state ("مرتّب تصاعديًا"); numbers are read as numbers.
- [ ] **Language.** Arabic text is read with the Arabic voice and Latin text (an email address) with
      an English voice, without switching manually.
- [ ] **Print preview.** The printable document is not part of this pass; see quickstart D14.

## Findings

Record each failure here: component, screen reader and version, what was spoken, what was
expected. Copy the failures that need a change into `tasks.md` as new tasks.

| # | Platform | Component | Spoken | Expected | Status |
|---|----------|-----------|--------|----------|--------|
|   |          |           |        |          |        |

## Sign-off

- Release: ______________  Date: ______________
- Android and TalkBack version: ______________  Voice: ______________
- Web, browser and screen reader version: ______________
- Tester (an Arabic speaker): ______________
