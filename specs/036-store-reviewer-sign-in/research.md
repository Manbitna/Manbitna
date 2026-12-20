# Research: Store reviewer sign-in

## R1 Where the bypass happens

- **Decision**: In the API code request only: issue the fixed code instead of a random one and skip the email.
- **Rationale**: Verification stays the single 001 path, so FR-009 rules, audit and sessions apply for free.
- **Alternatives**: A special case in verification (duplicates rules, skips the attempt lock); a magic
  session token (no expiry, no record); the demo build (Google reviews the production app).

## R2 How the setting reaches the handler

- **Decision**: Optional `Extension<ReviewSignIn>` layered by the Worker and devserver only when
  `REVIEW_SIGN_IN` parses.
- **Rationale**: Off by default in every test and build; no change to `Settings` literals.
- **Alternatives**: A `Settings` field (touches 48 files); a database row (would let an operator turn it
  on from the product, wider than needed).

## R3 Where the code comes from and how it is turned off

- **Decision**: OpenTofu variable `store_review_email` (default `""`). When set, a `random_password`
  of 6 digits makes the code; `worker_secrets.REVIEW_SIGN_IN` is `"email:code"`, else `"off:store-review"`.
  Rotation: change a `keepers` value (`store_review_rotation`). Off: set the email back to `""`.
- **Rationale**: Infra as code, no hand edits in a console; `wrangler secret bulk` overwrites but never
  deletes, so off is a value that does not parse (`off:store-review`); an empty secret might be refused.
- **Alternatives**: A hand-set secret (forbidden by the constitution).

## R4 Which builds honour it

- **Decision**: Production and staging set it only when a review needs it; demo never sets it.
- **Rationale**: Narrowest exposure.

## R5 How the reviewer school is created

- **Decision**: A `seed reviewer-school --email` subcommand reusing `tools/seed/src/demo/`, run by the
  production deploy after migrations (same owner URL from the OpenTofu outputs) only when
  `store_review_email` is set. Idempotent by a fixed slug.
- **Rationale**: CI already reaches the database as owner (migrations, `seed demo-template` in the demo
  deploy); reviewers get a populated school; nothing reaches other environments.
- **Alternatives**: A migration (runs in every database including tests and local, migrations never
  hold school data, cannot be undone cleanly); operator onboarding by hand (empty school, manual step).

## R6 Reusing the demo template in production

- **Decision**: `seed reviewer-school` writes the demo template's rows (`demo::build()`) through the
  same writer, skipping the demo-only `demo_personas` table, then sets the school `active`, gives it the
  slug `review` and moves the director persona's account to the reviewer email. Refuses on a database
  that holds the demo template (the ids are the template's).
- **Rationale**: Full, consistent fictional content with no new data code. Production has no demo
  template, so the ids are free there.
- **Limits**: dates stay around the anchor week (2026-11-29), so "today" views are empty later; other
  persona accounts keep `@demo.manbitna.invalid` addresses, which cannot receive a code, and nobody can
  sign in as them. Jobs run for an active school; its guardians have no devices and undeliverable
  addresses.

## R7 Guessing the fixed code

A fixed code is not renewed by a new request, and each request resets the five-try lock, so the limit
on guessing is the per-address code rate window of 001 (a few requests per window, five tries each):
at most a few dozen guesses per hour against 10^6 values. Mitigation: keep access on only during a
review, and rotate the code after each one.
