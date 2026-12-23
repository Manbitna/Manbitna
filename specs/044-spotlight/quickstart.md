# Check Spotlight stage 1

```bash
cargo test -p domain spotlight
```

```bash
cargo test -p access-tests --test access -- spotlight::
```

In the demo school, on web, Android and iPhone:

1. Director types «مريم»: pupils first, with class, then tasks. Opening a pupil's tasks works by Tab
   on the web and by the row's button on phones.
2. «ملاحظة مريم» and «مريم ملاحظه» open the same note draft.
3. Teacher sees only assigned pupils; guardian only their child; finance gets no attendance task.
4. Escape or Back unwinds one step and returns to the page as it was.

# Check stage 2

```bash
cargo test -p domain spotlight_values
```

In the demo school, on web, Android and iPhone:

1. Teacher types «غياب مريم أمس»: yesterday's date with weekday, one row per lesson. Opening the open
   register highlights Maryam and marks nothing.
2. Director types «جدول أحمد غدا», «إلغاء حصة غدا الثالثة أ» and «غياب الأستاذ أحمد غدا».
3. Finance types «دفعة أحمد 5000» and «٥٠٠٠ دفعة احمد»: same amount, one row per payer. Closing the
   form records nothing.
4. Director types «رسالة لأولياء الثالثة»: all third-year groups, then each. Leaving the composer
   without saving leaves no draft.

## 2026-12-23: phone surface and combined roles

Needs a fictional person who is both teacher and guardian in one demo school (add to the demo seed if
none exists) and a second school where the same account has a role.

1. Access suite: `cargo test -p access-tests --test access -- spotlight::`. With `roles=all`, every row
   is one a single role already returns; nothing from the second school; `as` of another account or
   school is `404`; without `roles=all` the answer is unchanged.
2. Phone: open search, type the child's name in the teacher role. The parent row is labelled; choosing it
   switches role, then opens.
3. iPhone and Android: 20 cycles of open, type, drag, tap. The keyboard never reopens by itself and the
   field never leaves the screen (SC-008).
4. Close with ×, Back, pull-down and empty-space tap; the previous page and scroll return.
