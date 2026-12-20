# Quickstart: Store reviewer sign-in

## Automated

```bash
cargo test -p app --test us1 -- reviewer
cargo test -p app --lib code::
```

Expected: the reviewer email signs in with the configured code and no mail is queued; any other email
gets a random code by mail; web sign-in rejects the configured code; with no extension or a malformed
value the reviewer email gets a random code by mail; five wrong tries lock the code. Running `seed reviewer-school` twice on a migrated database (without `--demo`) leaves one school `review`
and one director; on a demo database it refuses.

## Local

1. Start the devserver with `REVIEW_SIGN_IN=reviewer@example.test:<six digits>` in the environment and a
   fictional school whose director is that email.
2. In the Android app (pointing at the devserver), sign in with that email and code: the school opens.
3. Restart without the variable: the same email now receives an emailed code.

## Production

See infra/README.md, "Store reviewer access".
