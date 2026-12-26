# Quickstart: proving operator access works

Fictional school only. Tables and functions: [data-model.md](data-model.md),
[contracts/](contracts/).

## Setup

```sh
export MANBITNA_REQUIRE_DB=1   # with DATABASE_URL_OWNER set
cargo run -p devserver         # sign-in codes and notices at /dev/outbox
```

## Automated

```sh
cargo test -p access-tests --test access -- operator_access:: request_context:: demo_functions::
cargo test -p access-tests --test access -- demo_template::
cargo test -p app --test us6_us7 --test privacy
cargo test -p i18n
cargo run -p tokens -- parity
```

`operator_access::` covers:

1. an ended access, a removed operator and a closed school are refused on the next request;
2. under `read`, every change is refused, and no `GET` changes a row;
3. under `act`, a change is saved and its audit event names the operator, access and member;
4. school A's access reaches nothing of school B;
5. support memberships are absent from the directory, search, audiences and the last-manager count;
6. a ticket works once and expires;
7. an operator cannot give a platform operator's account anything in a school, or alter audit.

A route walk requests every `GET` page and API route of each role under a bound session and fails
on any error: it is what finds pages that write while being read.

## By hand

1. Sign in as `operator@example.test`, open the school with `act`, reason and code. Both directors'
   and managers' notices appear in the outbox.
2. Enter as a teacher. Compare home, menu and counts with the teacher's own session, then submit a
   register. It shows the teacher; the audit trail shows the operator.
3. As the director, end the access from the notice. The operator's next click is refused.
4. Open with `read`, enter as a guardian, open a message: it stays unread for the guardian.
5. Enter as support and print a list with salaries. The audit trail shows the request.
6. Repeat 2 and 3 on Android and iPhone.
