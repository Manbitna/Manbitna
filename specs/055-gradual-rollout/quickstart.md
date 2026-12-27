# Validating 055

## Automated

- `cargo test -p app --test <voice test file>` with a static provider: on, off, unknown for each flag (FR-006, FR-007).
- `cargo test -p access-tests --test access -- <voice module>::` for the `withdrawn` close and two-school isolation.
- `python3 tools/deploy/test-render-wrangler.py` for the `flagship` binding.
- `tofu plan` in staging shows one app and two flags, then no drift after a dashboard change.

## Staging walkthrough (fictional data)

1. Before any dashboard change: no voice entry anywhere.
2. Release school A. Its director sees the setting; school B's does not.
3. Narrow to teacher 1. Teacher 2 gets no entry; teacher 1's invited pupil joins.
4. Set a 1% teacher rollout followed by the school-off rule: a teacher outside the 1% gets no entry.
5. Start a lesson, withdraw school A: join refused within 1 minute, room closed by the next 10-minute run.
6. Compare the Worker's compressed size and CPU time before and after.
