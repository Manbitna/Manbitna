# Quickstart · checking 049

Run against the demo school with its six roles. Expected places are in [contracts/navigation.md](contracts/navigation.md).

## Automated

```bash
cargo test -p app --lib nav::
```

```bash
MANBITNA_REQUIRE_DB=1 cargo test -p app --test navigation_us1
```

```bash
MANBITNA_REQUIRE_DB=1 cargo test -p access-tests --test access -- menu_counts::
```

```bash
cargo run -p tokens -- parity
```

`navigation_us1` and `menu_counts` need `DATABASE_URL_OWNER`.

What they must prove:

1. Each role's entries, tabs and rows are the contract's, with every grant and with none.
2. Every path has one place, and every address of the old menu still answers 200 for the roles that had it.
3. No menu, tab, row or search result links to an address that answers 403 for that person.
4. Each count equals the number of rows of its list. It ignores the other school, ended memberships and suggestions, and a figure the person may not have is absent.
5. An administrator never receives `behaviourNotes`; a teacher receives neither `today` nor `notifications`.
6. `…/school` and `…/admin` answer as in "Kept answers".

## By hand, in Arabic

| Step | Expect |
|---|---|
| Director at 1440 × 900 | 11 entries visible without scrolling, long school name on its own rows |
| Open «اليوم», pick three days | The three days listed, entrances hidden, tab «الحصص» marked |
| Open «الغيابات والتعويض» | Opens on what needs a decision; «الغيابات» one click away |
| Open «إدارة المدرسة» › القاعات, go back | Back on «إدارة المدرسة» |
| Administrator without role management | «إدارة المدرسة» without «الحسابات والصلاحيات» |
| Teacher who coordinates cover, then one who does not | «التعويض» tab only for the first |
| Search «البحث في الحصص» | Offers «اليوم» |
| Open a push sent before the change | Same record |
| Dismiss the note, reload | Stays away |
| JavaScript off | Every entry, tab and row opens; no counts and no note |
| 200% text, 320 px wide, dark mode, a second palette | Nothing cut; the search and the person stay visible |
| Android and iPhone side by side with a 390 px browser | Same bar, School list, tabs and names |

## Budgets

- `cargo run -p tokens -- budget`: under 30 KB of compressed JavaScript per page.
- `menu/counts` under 5 ms of CPU and at most five database round trips, measured on staging.
- Time to usable for `office/today` no worse than before.
