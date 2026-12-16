# Quickstart: validate the suggestion box

```bash
docker compose up        # demo school with fictional suggestions
cargo test -p access-tests --test access -- suggestions::
cargo test -p app --test suggestions --test suggestions_api
cargo run -p tokens -- parity
```

1. Teacher: open صندوق الاقتراحات beside the inbox. School, role, name and who can read are shown
   before the field. Send; one dated entry, "تم الاستلام".
2. Director: the queue is oldest first. Start review, then defer without an explanation (refused),
   then with one. The item moves to answered.
3. Teacher: the answer is marked new until opened.
4. Director: enable guardians. Submit as a linked guardian, disable, reopen: history, no field.
5. Office staff with the switch off: no entry, and the URL returns not found.
6. 320 px wide: no horizontal scrolling.
