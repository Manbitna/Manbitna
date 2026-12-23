# Rollout gates: student behaviour notes (040)

Gates that cannot be checked in the repository. Each must be ticked, with who checked it and when,
before real school data reaches the feature. Merging does not wait for them; the pilot does.

## Before real data

- [ ] **Law 18-07 retention** (FR-034, constitution "Data protection"): the legal retention period for
  behaviour notes about minors is settled and recorded in the plan. Today notes are kept with no
  automatic removal; if the law sets a limit, FR-034 is amended and a purge job is planned.
- [ ] **Exported files** (FR-031a): the school agrees who may receive the director's CSV export and how
  long it keeps the files, and the agreement is recorded (founder question open in the Plannotator Inbox,
  thread "Spec 040 · behaviour notes").
- [ ] **Replies after a cover ends** (FR-026): the founder confirms the rule built here — the author keeps
  reading her own notes and their threads after her assignment ends, but can no longer write, correct or
  withdraw (one predicate, `app.behaviour_note_readable`, changes it). Founder question open in the Inbox.
- [ ] **Arabic copy review** (constitution I): an Arabic-speaking school user reviews every `behaviour-*`
  string, in particular the gendered presets for boys and girls and the family's lines.

## On devices and staging

- [ ] **SC-001**: a teacher writes and sends a one-motive note from the register in under 20 seconds on
  a low-end physical Android phone and on the oldest supported iPhone, with 200 % text.
- [ ] **Real push delivery** (FR-035, 037 FR-019, FR-021): FCM and APNs show only the school name and
  «لديك تنبيه جديد من {اسم المدرسة}.» on the lock screen; the push opens the note in one tap (SC-005).
- [ ] **Staff pushes** on real phones: a note to the direction, a direction acknowledgement and
  staff-thread messages reach the right phones through the staff-alert carrier, never the actor, and
  open the note.
- [ ] **CPU budget** (FR-043): on staging, a send for a full group (~35 pupils) and a 200-note export
  each stay under 10 ms of CPU and 50 subrequests (the local devserver does not enforce the limit).
- [ ] **SC-007** (praise at least half of the notes) is measured over the pilot's first term.

## Quickstart run (T077)

See "Quickstart results" below; filled after running `quickstart.md` on the demo school.

### Quickstart results

Not run yet.
