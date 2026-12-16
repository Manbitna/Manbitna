//! The attendance of the template (feature 004; feature 010 FR-014: every feature that adds school data adds
//! its demo data in the same change): the settings and the cover coordinator, a teacher's absence and what
//! the cover desk did about it, two weeks of submitted registers with a correction and a call to a family,
//! the receipts of the syncs and the events the outbox announced. Every one of 004's twelve tenant tables
//! holds rows, so a copy of the template shows each screen of the feature something to read.
//!
//! **A minimal, realistic set for now.** The pages of Users Stories 1 to 6 do not exist yet, so the data is
//! what their first versions will read; each story may extend it with its own scenario and bump the version.
//!
//! Dates are relative to the anchor week (Sunday 2026-11-29, the template's "this week"). The story below is
//! in the two weeks before it; feature 012 (FR-043) adds the registers of every other group for last week
//! and for the **anchor week itself**, so a home block that counts today's marks is never empty. A copy that
//! moves the template by whole weeks keeps only the registers whose session has ended at the moment of the
//! copy (`migrations/demo/D004_demo_registers_at_visit.sql`), so the registers of a session still to come are
//! not there to be seen. All of it is written through the paths the product uses, as the
//! template school's own system context: a register is created in progress, its marks are written, its
//! session is locked (`app.lock_session`) and taught, and only then is it submitted and released, so every
//! guard of 004 holds without a maintenance window.
//!
//! The story, in the school's Sunday-to-Thursday week and Africa/Algiers time (UTC+1, no change):
//!
//! - the teacher persona reported an absence for Tuesday of last week, 07:30 to 12:00; the cover coordinator
//!   (the administrator persona) confirmed it the next morning. Of its two sessions the office first marked
//!   «الأولى أ» *uncovered*, then, with a reason, assigned the external substitute; «الثانية أ» was cancelled.
//!   The substitute's register for «الأولى أ» was never taken, so it is outstanding: the office's follow-up
//!   list has something to show;
//! - a second absence is only reported (Wednesday of this week), so the cover desk has one waiting for
//!   confirmation;
//! - «الأولى أ» and «الثانية أ» (daily mode: one register per group and day, anchored on the first session)
//!   have their registers for the Sunday to Wednesday of the week before last and for Sunday, Monday and
//!   Wednesday of last week, taken by the teacher persona, submitted on time and released on submission; one
//!   absence was converted to excused by the administrator, with a reason (a correction), and the office
//!   phoned the guardian of another (a contact attempt with no answer);
//! - feature 012: every other group-day of last week has its register too, except the two Arabic groups'
//!   on Thursday; with the substitute's one of Tuesday, those are the three outstanding registers the director's
//!   home counts. The anchor week has a register for every group-day, except the two groups of the teacher
//!   persona on Wednesday: that is the day of her absence, reported and not yet confirmed, and nobody took them.

use chrono::{Duration, NaiveDate, NaiveTime};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::groups::{ARABIC_BEGINNERS, FIRST_A};
use super::people::TEACHER_1;
use super::rng::Rng;
use super::{ANCHOR, Ids, Rows, SCHOOL, TERM_1, ts};
use crate::Result;

/// The position of the second group the teacher persona teaches in the morning, «الثانية أ».
const SECOND_A: usize = 2;
/// The external substitute's position among the staff (the last of the twelve).
const SUBSTITUTE: usize = 11;
/// The position of the advanced Arabic group, taught on Sunday, Tuesday and Thursday afternoons.
const ARABIC_ADVANCED: usize = 6;
/// Africa/Algiers is UTC+1 all year: the times of the slots are local, the stored ones are UTC.
const LOCAL_OFFSET_HOURS: i64 = 1;
/// A register of feature 012's weeks is created three minutes into the day's first session and submitted
/// twenty minutes in, so it is always submitted before the session ends.
const CREATED_AFTER_MINUTES: i64 = 3;
const SUBMITTED_AFTER_MINUTES: i64 = 20;
/// The seed of the attendance marks, apart from the template's so that nothing else moves.
const SEED: u64 = 0x4154_5444_4e43_0004;

#[derive(Clone, Debug)]
pub struct Absence {
    pub id: Uuid,
    pub staff: Uuid,
    pub starts_at: String,
    pub ends_at: String,
    pub reason: &'static str,
    pub reported_by: Uuid,
    pub reported_at: String,
    pub confirmed: Option<(Uuid, String)>,
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub id: Uuid,
    pub group: usize,
    pub date: NaiveDate,
    pub absence: Uuid,
    pub kind: &'static str,
    pub note: Option<&'static str>,
    pub change_reason: Option<&'static str>,
    pub decided_at: String,
    pub supersedes: Option<Uuid>,
    pub superseded_at: Option<String>,
    pub substitute: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub struct Mark {
    pub id: Uuid,
    pub student: Uuid,
    pub mark: &'static str,
}

#[derive(Clone, Debug)]
pub struct Register {
    pub id: Uuid,
    pub group: usize,
    pub date: NaiveDate,
    pub batch: Uuid,
    /// Who opened and submitted it: the teacher persona for her own groups, the desk for the others.
    pub by: Uuid,
    pub created_at: String,
    pub due_at: String,
    pub submitted_at: String,
    pub marks: Vec<Mark>,
}

#[derive(Clone, Debug)]
pub struct Correction {
    pub id: Uuid,
    /// Index of the register and of the mark in it.
    pub register: usize,
    pub mark: usize,
    pub op: Uuid,
}

#[derive(Clone, Debug)]
pub struct Contact {
    pub id: Uuid,
    pub register: usize,
    pub mark: usize,
}

/// One outbox row: its dedupe key and payload (ids only) are built at write time from the rows above.
#[derive(Clone, Debug)]
pub struct Event {
    pub id: Uuid,
    pub kind: &'static str,
    pub key: String,
    pub payload: String,
    pub at: String,
}

#[derive(Clone, Debug, Default)]
pub struct Data {
    pub coordinator: Option<Uuid>,
    pub absences: Vec<Absence>,
    pub decisions: Vec<Decision>,
    pub assignment_ids: Vec<Uuid>,
    /// The registers of the story first, then those of feature 012's weeks.
    pub registers: Vec<Register>,
    /// How many of them belong to the story: only those have receipts of their syncs.
    pub story_registers: usize,
    pub corrections: Vec<Correction>,
    pub contact: Option<Contact>,
    pub events: Vec<Event>,
    /// Feature 020: the scans of two cards by the operator of a story register.
    pub check_ins: Vec<CheckIn>,
}

/// One log row of feature 020; an `accepted` one wrote its pupil's mark.
#[derive(Clone, Debug)]
pub struct CheckIn {
    pub register: usize,
    pub mark: usize,
    pub id: Uuid,
    pub scan: Uuid,
    pub outcome: &'static str,
}

/// The weekdays of the history: the Sunday to Wednesday of the week before last, then Sunday, Monday and
/// Wednesday of last week (Tuesday is the absence).
fn history() -> Vec<NaiveDate> {
    let before_last = ANCHOR - Duration::days(14);
    let last = ANCHOR - Duration::days(7);
    (0..4)
        .map(|d| before_last + Duration::days(d))
        .chain([0, 1, 3].map(|d| last + Duration::days(d)))
        .collect()
}

/// Tuesday of last week: the day of the confirmed absence.
fn absence_day() -> NaiveDate {
    ANCHOR - Duration::days(7) + Duration::days(2)
}

/// The pupils of a group on a date: enrolled students with a current enrolment.
fn roster(r: &Rows, group: usize, date: NaiveDate) -> Vec<Uuid> {
    let g = r.groups[group].id;
    r.enrolments
        .iter()
        .filter(|e| e.group == g && e.starts_on <= date && e.ends_on.is_none_or(|end| date < end))
        .filter(|e| {
            r.students
                .iter()
                .any(|s| s.id == e.student && s.status == "enrolled")
        })
        .map(|e| e.student)
        .collect()
}

/// The marks of a roster: mostly present, a few absent, late or excused.
fn marks_of(r: &Rows, rng: &mut Rng, ids: &mut Ids, group: usize, date: NaiveDate) -> Vec<Mark> {
    roster(r, group, date)
        .iter()
        .enumerate()
        .map(|(i, student)| {
            let mark = match rng.below(20) {
                0 => "absent",
                1 => "late",
                2 if i % 5 == 0 => "excused",
                _ => "present",
            };
            Mark {
                id: ids.id(),
                student: *student,
                mark,
            }
        })
        .collect()
}

/// A local time of a date as the UTC text `ts` writes, `plus_minutes` later.
fn utc(date: NaiveDate, local: &str, plus_minutes: i64) -> String {
    let time = NaiveTime::parse_from_str(local, "%H:%M").expect("a slot time");
    let at =
        date.and_time(time) + Duration::minutes(plus_minutes) - Duration::hours(LOCAL_OFFSET_HOURS);
    ts(at.date(), &at.time().to_string())
}

/// The group-days of the week that starts on `sunday`: (group, date, start, end) of the day's first
/// slot, which is the session a daily register is anchored on.
fn group_days(r: &Rows, sunday: NaiveDate) -> Vec<(usize, NaiveDate, &'static str, &'static str)> {
    let mut days = Vec::new();
    for (g, group) in r.groups.iter().enumerate() {
        for weekday in [7_i16, 1, 2, 3, 4, 5, 6] {
            if let Some(slot) = r
                .slots
                .iter()
                .filter(|s| s.group == group.id && s.weekday == weekday)
                .min_by_key(|s| s.start)
            {
                days.push((
                    g,
                    sunday + Duration::days(i64::from(weekday % 7)),
                    slot.start,
                    slot.end,
                ));
            }
        }
    }
    days.sort_by_key(|d| (d.1, d.2, d.0));
    days
}

pub fn build(r: &mut Rows, ids: &mut Ids) {
    let mut rng = Rng::new(SEED);
    let teacher_membership = r
        .personas
        .iter()
        .find(|p| p.0 == "teacher")
        .map(|p| p.1)
        .expect("the teacher persona");
    let administrator = r.administrator;
    let mut d = Data {
        coordinator: Some(ids.id()),
        ..Data::default()
    };

    // The absence of last Tuesday, reported the evening before, confirmed the next morning.
    let day = absence_day();
    let teacher_staff = r.staff[TEACHER_1].id;
    let confirmed = Absence {
        id: ids.id(),
        staff: teacher_staff,
        starts_at: ts(day, "06:30:00"),
        ends_at: ts(day, "11:00:00"),
        reason: "ارتباط عائلي",
        reported_by: teacher_membership,
        reported_at: ts(day - Duration::days(1), "17:40:00"),
        confirmed: Some((administrator, ts(day, "06:10:00"))),
    };
    // A second one, only reported, for Wednesday of this week.
    let upcoming_day = ANCHOR + Duration::days(3);
    let pending = Absence {
        id: ids.id(),
        staff: teacher_staff,
        starts_at: ts(upcoming_day, "06:30:00"),
        ends_at: ts(upcoming_day, "11:00:00"),
        reason: "موعد إداري",
        reported_by: teacher_membership,
        reported_at: ts(ANCHOR + Duration::days(1), "16:00:00"),
        confirmed: None,
    };
    let (confirmed_id, pending_id) = (confirmed.id, pending.id);
    d.absences = vec![confirmed, pending];

    // The cover desk on the confirmed absence: «الأولى أ» uncovered, then assigned (with a reason), and
    // «الثانية أ» cancelled.
    let uncovered = Decision {
        id: ids.id(),
        group: FIRST_A,
        date: day,
        absence: confirmed_id,
        kind: "uncovered",
        note: Some("لا يوجد معلّم متاح في الحصة الأولى بعد"),
        change_reason: None,
        decided_at: ts(day - Duration::days(1), "17:00:00"),
        supersedes: None,
        superseded_at: Some(ts(day - Duration::days(1), "18:30:00")),
        substitute: None,
    };
    let assigned = Decision {
        id: ids.id(),
        group: FIRST_A,
        date: day,
        absence: confirmed_id,
        kind: "assigned",
        note: None,
        change_reason: Some("أصبحت المعلّمة البديلة متاحة"),
        decided_at: ts(day - Duration::days(1), "18:30:00"),
        supersedes: Some(uncovered.id),
        superseded_at: None,
        substitute: Some(r.staff[SUBSTITUTE].id),
    };
    let cancelled = Decision {
        id: ids.id(),
        group: SECOND_A,
        date: day,
        absence: confirmed_id,
        kind: "cancelled",
        note: Some("أُلغيت الحصة وأُبلغت الأسر"),
        change_reason: None,
        decided_at: ts(day - Duration::days(1), "17:05:00"),
        supersedes: None,
        superseded_at: None,
        substitute: None,
    };
    d.assignment_ids = vec![ids.id()];
    d.decisions = vec![uncovered, assigned, cancelled];

    // The registers of the history, with deterministic marks: mostly present, a few absent, late or excused.
    for date in history() {
        for (group, created, submitted) in [
            (FIRST_A, "07:05:00", "07:25:00"),
            (SECOND_A, "08:20:00", "08:40:00"),
        ] {
            let marks = marks_of(r, &mut rng, ids, group, date);
            d.registers.push(Register {
                id: ids.id(),
                group,
                date,
                batch: ids.id(),
                by: teacher_membership,
                created_at: ts(date, created),
                // The day's register is due at the cutoff, 10:00 school time (09:00 UTC).
                due_at: ts(date, "09:00:00"),
                submitted_at: ts(date, submitted),
                marks,
            });
        }
    }
    d.story_registers = d.registers.len();
    // The first register of last Sunday is the one the stories look at: its first pupil is absent, the
    // second is the one whose absence was converted, and both are in the call and the correction.
    let focus = d
        .registers
        .iter()
        .position(|reg| reg.group == FIRST_A && reg.date == ANCHOR - Duration::days(7))
        .expect("last Sunday's register");
    d.registers[focus].marks[0].mark = "absent";
    d.registers[focus].marks[1].mark = "absent";
    d.corrections = vec![Correction {
        id: ids.id(),
        register: focus,
        mark: 1,
        op: ids.id(),
    }];
    d.contact = Some(Contact {
        id: ids.id(),
        register: focus,
        mark: 0,
    });

    // Feature 012: the registers of every other group-day of last week, then of the anchor week. Last
    // Thursday's two Arabic registers were never sent (with the substitute's of Tuesday: three outstanding).
    // On the Wednesday of the anchor week the teacher persona's two groups have none: she is away, and
    // her absence is still waiting for the desk.
    let last = ANCHOR - Duration::days(7);
    let never_sent = [
        (ARABIC_BEGINNERS, last + Duration::days(4)),
        (ARABIC_ADVANCED, last + Duration::days(4)),
    ];
    let own_groups = [FIRST_A, SECOND_A];
    let away = ANCHOR + Duration::days(3);
    let teacher_staff_id = r.staff[TEACHER_1].id;
    let wanted = group_days(r, last)
        .into_iter()
        // The 004 story already holds the teacher's own groups from Sunday to Wednesday.
        .filter(|(g, date, ..)| {
            !(own_groups.contains(g) && *date < last + Duration::days(4))
                && !never_sent.contains(&(*g, *date))
        })
        .chain(
            group_days(r, ANCHOR)
                .into_iter()
                .filter(|(g, date, ..)| !(own_groups.contains(g) && *date == away)),
        );
    let wanted: Vec<_> = wanted.collect();
    for (group, date, start, end) in wanted {
        let marks = marks_of(r, &mut rng, ids, group, date);
        let by = if r.groups[group].teacher == teacher_staff_id {
            teacher_membership
        } else {
            administrator
        };
        // The cutoff of a daily register is 10:00; a group that teaches past it is due after its last bell.
        let due_at = if end > "10:00" {
            utc(date, end, 15)
        } else {
            utc(date, "10:00", 0)
        };
        d.registers.push(Register {
            id: ids.id(),
            group,
            date,
            batch: ids.id(),
            by,
            created_at: utc(date, start, CREATED_AFTER_MINUTES),
            due_at,
            submitted_at: utc(date, start, SUBMITTED_AFTER_MINUTES),
            marks,
        });
    }

    // Feature 020: an operator scanned the persona's card and another pupil's card, then rescanned the first.
    if let Some(student) = r.student_persona {
        let found = d
            .registers
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, reg)| reg.date < ANCHOR)
            .find_map(|(i, reg)| {
                let mine = reg
                    .marks
                    .iter()
                    .position(|m| m.student == student && m.mark == "present")?;
                let theirs = reg
                    .marks
                    .iter()
                    .position(|m| m.student != student && m.mark == "present")?;
                Some((i, mine, theirs))
            });
        if let Some((register, mine, theirs)) = found {
            for (mark, outcome) in [
                (mine, "accepted"),
                (theirs, "accepted"),
                (mine, "already_recorded"),
            ] {
                d.check_ins.push(CheckIn {
                    register,
                    mark,
                    id: ids.id(),
                    scan: ids.id(),
                    outcome,
                });
            }
        }
    }

    // The events the outbox announced, all processed; the keys and the payloads hold ids only.
    let reg = &d.registers[focus];
    let mut event = |kind: &'static str, key: String, payload: String, at: String| Event {
        id: ids.id(),
        kind,
        key,
        payload,
        at,
    };
    d.events = vec![
        event(
            "absence.reported",
            format!("absence.reported:{confirmed_id}"),
            format!("{{\"absence_id\": \"{confirmed_id}\"}}"),
            ts(day - Duration::days(1), "17:40:00"),
        ),
        event(
            "absence.confirmed",
            format!("absence.confirmed:{confirmed_id}"),
            format!("{{\"absence_id\": \"{confirmed_id}\"}}"),
            ts(day, "06:10:00"),
        ),
        event(
            "absence.reported",
            format!("absence.reported:{pending_id}"),
            format!("{{\"absence_id\": \"{pending_id}\"}}"),
            ts(ANCHOR + Duration::days(1), "16:00:00"),
        ),
    ];
    for dec in &d.decisions {
        let (id, absence) = (dec.id, dec.absence);
        d.events.push(Event {
            id: ids.id(),
            kind: "cover.decided",
            key: format!("cover.decided:{id}"),
            payload: format!("{{\"decision_id\": \"{id}\", \"absence_id\": \"{absence}\"}}"),
            at: dec.decided_at.clone(),
        });
    }
    for (i, m) in reg.marks.iter().take(2).enumerate() {
        let (register, student, mark) = (reg.id, m.student, m.id);
        let key = if i == 1 {
            format!("attendance.visible:{register}:{student}:1")
        } else {
            format!("attendance.visible:{register}:{student}:absent")
        };
        let payload = if i == 1 {
            format!(
                "{{\"register_id\": \"{register}\", \"student_id\": \"{student}\", \"mark_id\": \"{mark}\", \"seq\": 1}}"
            )
        } else {
            format!(
                "{{\"register_id\": \"{register}\", \"student_id\": \"{student}\", \"mark_id\": \"{mark}\"}}"
            )
        };
        d.events.push(Event {
            id: ids.id(),
            kind: "attendance.visible",
            key,
            payload,
            at: reg.submitted_at.clone(),
        });
    }
    r.attendance = d;
    for (days_before, action, entity_type, entity_id) in audit(r) {
        r.audit.push(super::Audit {
            id: ids.id(),
            days_before,
            action,
            entity_type,
            entity_id,
        });
    }
}

/// The attendance audit events of the template's own history, for the audit page.
pub fn audit(r: &Rows) -> Vec<(i64, &'static str, &'static str, Uuid)> {
    let d = &r.attendance;
    let mut out = vec![
        (8, "absence.reported", "teacher_absence", d.absences[0].id),
        (7, "absence.confirmed", "teacher_absence", d.absences[0].id),
        (5, "absence.reported", "teacher_absence", d.absences[1].id),
    ];
    out.extend(
        d.decisions
            .iter()
            .map(|dec| (7, "cover.decided", "cover_decision", dec.id)),
    );
    if let Some(c) = &d.contact {
        out.push((7, "contact.attempted", "family_contact_attempt", c.id));
    }
    out.extend(d.corrections.iter().map(|c| {
        (
            7,
            "attendance.corrected",
            "attendance_mark",
            d.registers[c.register].marks[c.mark].id,
        )
    }));
    out
}

fn digest(label: &str) -> Vec<u8> {
    Sha256::digest(label.as_bytes()).to_vec()
}

/// The first session of a group on a date, by start time: the anchor of a daily register.
async fn session_of(tx: &Transaction<'_>, group: Uuid, date: NaiveDate) -> Result<Uuid> {
    let row = tx
        .query_opt(
            "SELECT id FROM public.sessions WHERE school_id = $1 AND group_id = $2 AND session_date = $3 ORDER BY start_time, id LIMIT 1",
            &[&SCHOOL, &group, &date],
        )
        .await?;
    row.map(|row| row.get::<_, Uuid>(0))
        .ok_or_else(|| format!("the template has no session of group {group} on {date}").into())
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let d = &r.attendance;
    let teacher_membership = r
        .personas
        .iter()
        .find(|p| p.0 == "teacher")
        .map(|p| p.1)
        .expect("the teacher persona");
    let administrator = r.administrator;

    // The settings: the defaults the trigger wrote, stated; and the cover coordinator, from the start of term.
    tx.execute(
        "UPDATE public.attendance_settings SET release_policy = 'on_submission', correction_window_teaching_days = 1, \
                daily_cutoff_time = TIME '10:00', session_grace_minutes = 15, updated_by = $2, updated_at = $3::text::timestamptz \
          WHERE school_id = $1",
        &[&SCHOOL, &r.director, &ts(TERM_1.0, "08:00:00")],
    )
    .await?;
    if let Some(id) = d.coordinator {
        tx.execute(
            "INSERT INTO public.cover_coordinators (id, school_id, membership_id, starts_on, designated_by, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6::text::timestamptz)",
            &[&id, &SCHOOL, &administrator, &TERM_1.0, &r.director, &ts(TERM_1.0, "08:00:00")],
        )
        .await?;
    }

    // The absences: reported, then the first one confirmed.
    for a in &d.absences {
        tx.execute(
            "INSERT INTO public.teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, \
                    on_behalf, entered_after_start, created_at) \
             VALUES ($1, $2, $3, $4::text::timestamptz, $5::text::timestamptz, $6, 'reported', $7, $8::text::timestamptz, false, false, $8::text::timestamptz)",
            &[&a.id, &SCHOOL, &a.staff, &a.starts_at, &a.ends_at, &a.reason, &a.reported_by, &a.reported_at],
        )
        .await?;
        if let Some((by, at)) = &a.confirmed {
            tx.execute(
                "UPDATE public.teacher_absences SET status = 'confirmed', confirmed_by = $3, confirmed_at = $4::text::timestamptz \
                  WHERE school_id = $1 AND id = $2",
                &[&SCHOOL, &a.id, by, at],
            )
            .await?;
        }
    }

    // The cover decisions, in the order they were taken; a superseded one is closed before the next opens.
    for dec in &d.decisions {
        let session: Uuid = session_of(tx, r.groups[dec.group].id, dec.date).await?;
        tx.execute(
            "INSERT INTO public.cover_decisions (id, school_id, session_id, absence_id, kind, note, change_reason, late, decided_by, decided_at, supersedes_id) \
             VALUES ($1, $2, $3, $4, $5::text::public.cover_decision_kind, $6, $7, false, $8, $9::text::timestamptz, $10)",
            &[&dec.id, &SCHOOL, &session, &dec.absence, &dec.kind, &dec.note, &dec.change_reason, &administrator, &dec.decided_at, &dec.supersedes],
        )
        .await?;
        if let Some(at) = &dec.superseded_at {
            tx.execute(
                "UPDATE public.cover_decisions SET superseded_at = $3::text::timestamptz, end_cause = 'replaced' WHERE school_id = $1 AND id = $2",
                &[&SCHOOL, &dec.id, at],
            )
            .await?;
        }
        if let Some(substitute) = dec.substitute {
            tx.execute(
                "INSERT INTO public.cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id, published_at) \
                 VALUES ($1, $2, $3, $4, $5, $6::text::timestamptz)",
                &[&d.assignment_ids[0], &SCHOOL, &dec.id, &session, &substitute, &dec.decided_at],
            )
            .await?;
        }
        if dec.kind == "cancelled" {
            // 003's cancellation, as db::sessions::cancel writes it.
            tx.execute(
                "UPDATE public.sessions SET status = 'cancelled', cancel_reason = 'teacher_absence', cancel_note = $3, updated_at = $4::text::timestamptz \
                  WHERE school_id = $1 AND id = $2",
                &[&SCHOOL, &session, &dec.note, &dec.decided_at],
            )
            .await?;
        }
    }

    // The registers: created in progress, marked, the session locked and taught, then submitted and released.
    let mut registers = Vec::new();
    for reg in &d.registers {
        let session: Uuid = session_of(tx, r.groups[reg.group].id, reg.date).await?;
        let group = r.groups[reg.group].id;
        let by = reg.by;
        tx.execute(
            "INSERT INTO public.registers (id, school_id, session_id, group_id, register_date, scope, status, revision, created_at, created_by, due_at) \
             VALUES ($1, $2, $3, $4, $5, 'day', 'in_progress', 1, $6::text::timestamptz, $7, $8::text::timestamptz)",
            &[&reg.id, &SCHOOL, &session, &group, &reg.date, &reg.created_at, &by, &reg.due_at],
        )
        .await?;
        let m_ids: Vec<Uuid> = reg.marks.iter().map(|m| m.id).collect();
        let m_students: Vec<Uuid> = reg.marks.iter().map(|m| m.student).collect();
        let m_marks: Vec<&str> = reg.marks.iter().map(|m| m.mark).collect();
        let scanned: Vec<Uuid> = d
            .check_ins
            .iter()
            .filter(|c| c.register == registers.len() && c.outcome == "accepted")
            .map(|c| reg.marks[c.mark].id)
            .collect();
        let m_sources: Vec<&str> = reg
            .marks
            .iter()
            .map(|m| {
                if scanned.contains(&m.id) {
                    "check_in_card"
                } else {
                    "teacher"
                }
            })
            .collect();
        tx.execute(
            "INSERT INTO public.attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, received_at, batch_id, source) \
             SELECT m.id, $1, $2, m.student, m.mark::text::public.attendance_mark, $3, $4::text::timestamptz, $5::text::timestamptz, $6, \
                    m.source::text::public.mark_source \
               FROM unnest($7::uuid[], $8::uuid[], $9::text[], $10::text[]) AS m(id, student, mark, source)",
            &[&SCHOOL, &reg.id, &by, &reg.created_at, &reg.submitted_at, &reg.batch, &m_ids, &m_students, &m_marks, &m_sources],
        )
        .await?;
        tx.execute("SELECT app.lock_session($1, true)", &[&session])
            .await?;
        let roster = i16::try_from(reg.marks.len()).map_err(|_| "a roster over 32,000 pupils")?;
        tx.execute(
            "UPDATE public.registers SET status = 'submitted', revision = 2, roster_size = $3, submitted_at = $4::text::timestamptz, \
                    submitted_by = $5, submitted_batch_id = $6, released_at = $4::text::timestamptz, release_kind = 'automatic' \
              WHERE school_id = $1 AND id = $2",
            &[&SCHOOL, &reg.id, &roster, &reg.submitted_at, &by, &reg.batch],
        )
        .await?;
        registers.push((session, reg.id));
    }

    // The receipts of the last two submissions of last week.
    for (reg, (session, _)) in d
        .registers
        .iter()
        .zip(&registers)
        .take(d.story_registers)
        .rev()
        .take(2)
    {
        let hash = digest(&format!("demo-batch-{}", reg.batch));
        let response = format!(
            "{{\"revision\": 2, \"applied\": {}, \"submitted\": true, \"replayed\": false}}",
            reg.marks.len()
        );
        tx.execute(
            "INSERT INTO public.register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_at, received_by) \
             VALUES ($1, $2, $3, 'marks', $4, $5::text::jsonb, $6::text::timestamptz, $7)",
            &[&SCHOOL, &reg.batch, session, &hash, &response, &reg.submitted_at, &teacher_membership],
        )
        .await?;
    }

    // A correction by the administrator: absent to excused, with a reason (no health detail, as the hint asks).
    for c in &d.corrections {
        let reg = &d.registers[c.register];
        let student = reg.marks[c.mark].student;
        let at = ts(reg.date + Duration::days(1), "08:15:00");
        tx.execute(
            "INSERT INTO public.attendance_corrections (id, school_id, mark_id, register_id, student_id, seq, from_mark, to_mark, reason, \
                    corrected_by, corrected_at, marked_at, batch_id, op_id) \
             VALUES ($1, $2, $3, $4, $5, 1, 'absent', 'excused', 'قدّمت الأسرة عذرًا مكتوبًا', $6, $7::text::timestamptz, $7::text::timestamptz, $8, $9)",
            &[&c.id, &SCHOOL, &reg.marks[c.mark].id, &reg.id, &student, &administrator, &at, &c.op, &c.op],
        )
        .await?;
    }

    // The office phoned the guardian of the first absent pupil: a reference to the number, no answer.
    if let Some(c) = &d.contact {
        let reg = &d.registers[c.register];
        let student = reg.marks[c.mark].student;
        let guardian = r
            .links
            .iter()
            .filter(|l| l.student == student && l.ends_on.is_none())
            .min_by_key(|l| l.priority)
            .map(|l| l.guardian)
            .ok_or("the focus pupil has no guardian")?;
        let number: Uuid = tx
            .query_one(
                "SELECT n.id FROM public.contact_numbers n JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id \
                  WHERE n.school_id = $1 AND g.id = $2 AND n.ends_on IS NULL",
                &[&SCHOOL, &guardian],
            )
            .await?
            .get(0);
        let (started, done) = (ts(reg.date, "09:10:00"), ts(reg.date, "09:12:00"));
        tx.execute(
            "INSERT INTO public.family_contact_attempts (id, school_id, student_id, guardian_id, contact_number_id, purpose, attendance_mark_id, \
                    started_by, started_at, outcome, outcome_by, outcome_at, note) \
             VALUES ($1, $2, $3, $4, $5, 'absence_follow_up', $6, $7, $8::text::timestamptz, 'no_answer', $7, $9::text::timestamptz, 'لم يُجب أحد، ستُعاد المحاولة')",
            &[&c.id, &SCHOOL, &student, &guardian, &number, &reg.marks[c.mark].id, &administrator, &started, &done],
        )
        .await?;
    }

    // Feature 020: two accepted cards and one duplicate on a past register.
    for c in &d.check_ins {
        let reg = &d.registers[c.register];
        let (session, register) = registers[c.register];
        let student = reg.marks[c.mark].student;
        tx.execute(
            "INSERT INTO public.check_in_attempts (id, school_id, scan_id, membership_id, student_id, session_id, register_id, \
                    code_kind, scanned_at, received_at, outcome, request_hash) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'card', $8::text::timestamptz, $8::text::timestamptz, \
                     $9::text::public.check_in_outcome, $10)",
            &[&c.id, &SCHOOL, &c.scan, &reg.by, &student, &session, &register, &reg.created_at, &c.outcome,
              &digest(&format!("demo-check-in-{}", c.scan))],
        )
        .await?;
    }

    // The outbox: every event announced and processed.
    for e in &d.events {
        tx.execute(
            "INSERT INTO public.attendance_outbox (id, school_id, kind, dedupe_key, payload, created_at, enqueued_at, processed_at, attempts) \
             VALUES ($1, $2, $3::text::public.outbox_kind, $4, $5::text::jsonb, $6::text::timestamptz, $6::text::timestamptz, $6::text::timestamptz, 0)",
            &[&e.id, &SCHOOL, &e.kind, &e.key, &e.payload, &e.at],
        )
        .await?;
    }
    Ok(())
}
