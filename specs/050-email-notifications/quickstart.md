# Validation

Fictional demo school; every email lands in the demo mailbox.

1. `cargo test` and `cargo test -p access-tests --test access -- notifications::`.
2. Record Salma's arrival: the guardian's push names her and the time; no email.
3. Turn email on for attendance, repeat: push and email, same line, details table.
4. Send a behaviour note: names teacher and child, no note text anywhere.
5. Mandatory category: push switch locked, email switch works (web, Android, iPhone).
6. End the guardian link before dispatch: nothing is sent.
7. Set the daily limit below the queue: sign-in code still sends; the rest waits, then is recorded as skipped.
8. Publish a notice, send a suggestion and open a thread, each with and without a title, on web, Android and iPhone: lists, pages and push lines read correctly.
