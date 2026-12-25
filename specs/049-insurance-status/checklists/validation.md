# Validation: Insurance status (2026-12-25)

## Run

- `cargo test -p app -p db -p domain -p seed -p tokens` on Postgres 17: 10 tests fail, the same 10 as on
  the untouched base commit (55463306): `attendance_records` (2), `inbox` (1), `navigation_us1` (1),
  `students_us2` (2), `tuition_us5` (1), `us1` (2), `us4_us5` (1).
- `cargo test -p access-tests --test access`: the one failure of the full run (record statement budget)
  is fixed; the `students` and `demo_` suites passed afterwards.
- `cargo test -p app --features demo --lib --test demo --test demo_mailbox`: passed.
- `cargo run -p tokens -- parity`: passed.
- iPhone: app and test targets build; tests not run. `ios/scripts/lint.sh` passed.

## Open

- Android: **not compiled, not tested** (only JDK 25 on this machine). CI is the first build.
- No manual walk through `quickstart.md` on web, Android or iPhone.
- Tests not written: iPhone contract tests (T017); finance officer, guardian, student and operator
  cases in the access suite (T006; roles are covered by the policy table); filtered print document (T021).

## Arabic copy for school review

التأمين · مؤمَّن · غير مؤمَّن · تعيين كمؤمَّن · إلغاء التأمين, and the result and audit lines in
`locales/ar.ftl` (`insurance-changed`, `audit-action-insurance-set`).
