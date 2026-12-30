# Quickstart: Announced absence

Run the local demo and enter as guardian, director and teacher.

1. Guardian: Home, «إبلاغ عن غياب», pick a reason, send. The child's page shows it. Change it, cancel it.
2. Teacher: a register of the day shows «أبلغت الأسرة بالغياب»; «تعليم الباقين حاضرين» leaves the pupil unmarked.
3. Director: Home counts today's announced pupils and opens «مُبلَّغ عنهم». The demo mailbox holds the general line.
4. Director: record a report from a pupil's attendance page, cancel one with a reason.

```bash
cargo test -p domain pupil_absence
cargo test -p access-tests --test access -- pupil_absence_notices::
cargo test -p app --test mcp pupil_absence
cargo test -p app --features demo --test demo_mailbox announced
```
