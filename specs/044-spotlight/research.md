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

# Stage 2

## Where values are read
- **Decision**: server, a pure module `crates/domain/src/spotlight_values.rs`.
- **Why**: one reading for web, two apps and MCP; testable with a fixed `today`.
- **Rejected**: client parsing (three copies); a date or natural-language crate (size, no Arabic gain).

## Editing a recognised part
- **Decision**: each part carries the query without it and, for choices, replacement queries.
- **Why**: the field stays the only state; Back and undo work as for any typing.
- **Rejected**: a separate set of parameters for chosen values (two sources of truth).

## Register prefill
- **Decision**: highlight and suggest (founder, 2026-12-22). A preselected mark would be saved at once.

## Year audiences
- **Decision**: match group names (founder, 2026-12-22). Rejected: a year-level field on groups.

## Amount in a URL
- **Decision**: the web opens the existing payment form with `?amount=`, which it already reads.
- **Why**: a second POST route only to hide an amount is not worth it: no free text or name is in the
  URL, logs keep route templates, the page is `no-store`.
