# Validate desktop office records

Use a fictional local database and the [repository setup](../../README.md). Set `DATABASE_URL_OWNER` for the database checks and `MANBITNA_REQUIRE_DB=1` so missing database access fails the suite.

Run these once the relevant implementation slice lands.

```sh
cargo test -p app --test students_us2 --test students_us3 --test students_us4_us5
cargo test -p app --test groups_us3 --test progress
cargo test -p access-tests --test access -- students_links:: students_link_access:: students_history::
npx playwright test tests/e2e/students/links.spec.ts tests/e2e/data-views.spec.ts --project desktop
```

Add the focused 058 browser coverage during task breakdown and run it alongside the existing cases. If Fluent changes, run `cargo run -p i18n-export` and `cargo test -p i18n`.

1. Open all six views at 860, 960, 1024, 1058, 1068, 1120, 1180, 1280 and 1400 px. Compare card, label and value rectangles before Edit, after Edit and after Cancel. Expect zero displacement. Check keyboard dismissal and focus return at narrow widths.
2. Use two children with different payers. Change one link and schedule a future change. Check current and historical permissions and prior charges. Reorder two contacts and verify the first contact on the overview. Repeat with two tabs and an unchanged membership set, then with a link removed. Both stale saves must leave the winning state intact. Check same-day audit with distinct reasons.
3. Repeat reads, print and direct form submissions with restricted contact visibility, a different school, unrelated child, sibling under another payer and expired cover. Try a revoked grant on a previously opened draft. Compare two schools with different dates or digits.
4. In both lists combine search, a filter, a sort and selected rows. Check result counts, row heights, printed scope and guardian invite target. Verify that missing numbers never match unconfirmed.
5. At 1058 × 960 px open an empty-state progress summary and verify results, goals and feedback fit. Change period and compare the PDF, detail tabs, family view and phone layout with baseline behavior. Check Arabic error copy with an Arabic-speaking reviewer.

## Local checks

- The 058 browser tests passed against the local fictional database and the rebuilt server. They check all six pages at the nine widths above, profile edit and cancel geometry, reorder preview and cancel, and permission-card geometry at three widths on both records.
- The roster invitation browser check passed: its target matched the person on the linked guardian record.
- The inline student refusal test passed against PostgreSQL. The group and progress integration tests passed earlier in this implementation.
- The targeted `students_links`, `students_link_access` and `students_history` access modules passed all 17 tests against PostgreSQL, including a reorder followed by a scheduled permission change.
- All 12 `students_us4_us5` integration tests passed against PostgreSQL after rebuilding the embedded translations. The new translation regression passed for Arabic, French and English.
- Both `students_budget` tests passed against PostgreSQL. The existing link and data-view browser cases passed apart from the WebKit case, which timed out while launching WebKit alongside Chromium. An isolated WebKit run passed the same row-link hit test. The affected phone-history and restricted-contact cases passed on rerun after their form selector was scoped.
- A 25-student office roster stayed within 20 database statements, including guardian invitation lookups.
- All four existing guardian-link browser cases passed in the phone viewport against the local fictional database.
- The family isolation and student read/write access-matrix modules passed all 14 tests against PostgreSQL, including another school, an unrelated child and a sibling with another payer.
- The school isolation, student search and relationship modules passed all 27 tests against PostgreSQL.
- Fluent export and `cargo test -p i18n` passed. Component CSS was regenerated and the changed JavaScript passed syntax checks.
- Two `students_us2` tests failed in both this worktree and a clean copy of HEAD: `a_withdrawn_child_is_shown_with_the_not_enrolled_chip_and_history_only` and `the_office_homes_list_the_enrolment_queue_at_most_twenty_with_the_reason_in_words`.
- Arabic copy review by a school reviewer, the combined-browser WebKit test, and the full access and print matrix remain open.

The Arabic copy was reviewed for the contact order, stale-save message, and phone confirmation. The browser checks also exercised the Arabic labels for withdrawal, re-enrolment, and the timetable.
