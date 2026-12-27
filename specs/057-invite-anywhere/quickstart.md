# Quickstart: check Invite from anywhere

Needs Postgres 17. Fictional demo school only.

```bash
MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1 cargo run -p devserver --features demo
```

`DATABASE_URL_OWNER` must point at the local database.

As the director:

1. Teachers: a row without an account. Tap invite. A message with cancel appears, the row reads
   sent, the demo mailbox has one email.
2. Cancel from the message. The row offers invite again.
3. A person without an email: the form asks for it and sends in one step.
4. Header action on Guardians: the summary counts eligible and skipped; confirm; the rows update.
5. A student page, guardians tab: call and invite stay, the rest is under ⋯.
6. Open the form, type two letters, pick a teacher: only three permissions under the closed section.
7. Walk every place in FR-001.

As a teacher and as an administrator without role management: no invite control and no state, and
posting to the invite routes is refused.

Automated:

```bash
cargo test -p access-tests --test access -- invite_anywhere::
cargo test -p app --test invite_anywhere
cargo test -p app --features demo --test demo_mailbox
cargo run -p i18n-export && cargo test -p i18n
cargo run -p tokens -- parity
```
