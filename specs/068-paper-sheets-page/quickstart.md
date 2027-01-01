# Validate

Start the demo (`MANBITNA_DEMO=1 cargo run -p devserver --features demo`, database variables as in `README.md`),
enter as the director, open «المتابعة الورقية».

1. Views show counts; search and filters narrow the list.
2. Print: step back one week; dates and page count change; the PDF is that week's.
3. Teacher page: same dialog, that teacher only.
4. Teachers tab: change a way of working, stay on the tab, print from a row.
5. Check-in: camera, image, typed number; type a number and Enter with no field selected; undo. Count and line follow.
6. Repeat 1 to 5 at 390 px and in dark.
7. Preview on the demo school stays within 10 ms CPU and 50 subrequests.

Tests: `cargo test -p app --test paper`, `cargo test -p i18n`, `cargo run -p tokens -- parity`; CI labels
`ci:access`, `ci:e2e`, `ci:demo`, `ci:android`, `ci:ios`.
