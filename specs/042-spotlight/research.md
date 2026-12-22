# Research: Spotlight (stage 1)

## Where ranking runs
- **Decision**: server, `crates/domain`.
- **Why**: one implementation for web, two apps and MCP; access filtering happens before ranking (FR-010).
- **Rejected**: ranking on each client (three copies, and candidates must reach the device first).

## Finding records
- **Decision**: reuse the existing permission-checked directory queries with the longest name word,
  then require every word in Rust.
- **Why**: no new access rule to prove. A pilot school has a few hundred records.
- **Limit**: at most 100 candidates per kind. Beyond that, move the all-words filter into SQL.

## Task and synonym words
- **Decision**: Fluent messages `spotlight-task-<key>` and `spotlight-alias-<key>`.
- **Why**: no user-facing strings in code; French and English aliases ship with their translations.

## Spelling suggestion (FR-008)
- **Decision**: one-edit check (insert, delete, substitute, transpose) in Rust over task words and the
  names the person may see, only when nothing matches directly.
- **Rejected**: `fuzzystrmatch` (new extension), trigram similarity (cannot express one edit).

## Attached preposition (FR-007)
- **Decision**: strip a leading «ل» or «لل» from a typed word when the bare word matches and the typed
  one does not. Stored names are untouched.

## Old `/search`
- **Decision**: keep it. Apps in the stores still call it.
