# Quickstart: Insurance status

Run the local demo (`docker compose up`), enter as director.

1. Students: select several, «mark insured»; the column changes and the count is reported. Repeat: 0 changed.
2. Filter «insured», print: the PDF holds exactly those rows, the column and the filter name.
3. Teachers, then Employees: same; a person in both shows one status.
4. People: the insurance column is where form of address was, on screen and in print; a
   guardian-only person shows no status.
5. Enter as teacher and as guardian: no column, filter or action anywhere.
6. Repeat 1–4 on Android and iPhone.

```bash
cargo test -p domain
```
```bash
cargo test -p access-tests --test access -- insurance::
```
```bash
cargo run -p tokens -- parity
```
