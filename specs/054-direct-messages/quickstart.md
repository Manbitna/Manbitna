# Quickstart: validating 054

Needs a local database: `DATABASE_URL_OWNER`, `MANBITNA_REQUIRE_DB=1`, `MANBITNA_TEST_TEMPLATE` as in CI.

```bash
cargo test -p domain may_message
cargo test -p access-tests --test access -- conversations:: inbox_threads:: request_context:: demo_template:: tenant_isolation::
cargo test -p app --test conversations
cargo test -p app --features demo --test demo_mailbox
cargo run -p i18n-export && cargo test -p i18n
cargo run -p tokens -- parity
```

By hand, on the demo school:

1. Director writes to a teacher and to a guardian from their pages; both reply; a second teacher sees nothing.
2. Teacher finds no «مراسلة» and no recipient for a guardian outside their classes.
3. Guardian replies and has no way to start a message.
4. End the teaching assignment: history stays, sending is refused.
5. Report a message; the director or an administrator opens it with a reason, both participants see the review, and the report can be closed.
6. The demo mailbox holds the push and, with email switched on, the email; neither contains the message text.
