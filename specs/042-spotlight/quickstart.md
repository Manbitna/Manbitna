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
