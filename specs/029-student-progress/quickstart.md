# Validation — 029

## Run

```bash
cargo test -p domain progress
cargo test -p access-tests --test access -- progress::
cargo test -p access-tests --test access -- demo_template::
cargo run -p tokens -- parity
```

Then start the demo school the way [010](../010-demo-school/quickstart.md) describes.

## Walk through

1. Teacher: open a pupil of your group, record page 562 with 19/20 and 10 assigned repetitions,
   add 5. Guardian sees both at once. A teacher of another group gets no access.
2. Assign الملك 4–7, record five of ten, switch the unit to quarters, finish the original
   assignment. Totals rise by ten and ten; the mark is unchanged.
3. As guardian preview every unit. Nothing changes for the teacher.
4. Submit a register with one unexcused and one excused day. Only the unexcused day is deducted;
   set the deduction to 3 as director and check again.
5. Create an exercise due yesterday, record a late hand-in. One fewer missing item; grades same.
6. Filter the roster for incomplete practice, open a pupil, print: one A4 page, no controls.
7. Reach a goal and print the certificate: school identity, one pupil.

Repeat 1, 4 and 6 at 320, 390 and 1280 px and in the second fixture school.

The walkthrough’s own checks (2026-12-15) are in the git history of this file.
