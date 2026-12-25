# 047 quickstart

Prerequisites: local Postgres and devserver as in `infra/README.md`; demo school seeded
(`tools/seed`, version bumped by this feature).

## Walkthrough (demo school)
1. Director: activities list shows one upcoming and one past. Create one with two groups, two single
   pupils and a teacher, a staff member and a guardian as supervisors. Publish.
2. Next steps: leave three ticked, send. The demo mailbox holds the invitations and supervisor asks.
3. Guardian: answer from Home with a note. The office counts move; change the answer before the deadline.
4. Office: record another answer by phone, remind the rest, print with and without numbers.
5. Guardian supervisor: accept; sees names, groups and answers, no numbers or notes. Join the group.
6. Teacher: open a register overlapping the activity: participants show «في نشاط», no mark written.
7. Change the time: guardians are asked again. Cancel with a reason.
8. Repeat 1 to 6 on Android and iPhone.

## Checks
```bash
cargo test -p domain activities
cargo test -p access-tests --test access -- activities::
cargo test -p app
cargo run -p tokens -- parity
```
