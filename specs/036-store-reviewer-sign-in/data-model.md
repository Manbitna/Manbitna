# Data model: Store reviewer sign-in

No schema change.

## ReviewSignIn (in memory, from the `REVIEW_SIGN_IN` secret)

| Field | Rule |
|---|---|
| email | Passes 001 `normalise_email`; compared after the same normalisation |
| code | Exactly six ASCII digits (`normalise_code`) |

Parse rules: split on the last `:`; empty, missing part or invalid part means **off** (no extension).

## Reviewer school and account (ordinary 001/008 records)

Written by `seed reviewer-school --email <address>` from the demo modules (010) under one fixed slug;
the reviewer email holds one director membership there and no other. Fictional people only. A second
run finds the slug and writes nothing.
