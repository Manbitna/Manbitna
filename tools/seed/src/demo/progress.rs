//! The learning records of the demo school (feature 029): recitations, repetition assignments and their
//! practice for the pupils the teacher, guardian and student personas see.

use domain::progress::{Interval, Preference, Unit, page, verses};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::groups::FIRST_A;
use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Lesson {
    pub id: Uuid,
    pub student: Uuid,
    pub passage: Interval,
    /// Days before the anchor week's first day.
    pub days_before: i64,
    pub kind: &'static str,
    pub mark: Option<i16>,
    pub errors: i16,
    pub prompts: i16,
    pub target: i16,
    /// The repetitions done, and the id of their row.
    pub practice: Option<(Uuid, i16)>,
    pub actor: Uuid,
}

/// The learning unit of the first pupils; the others keep the default page (029 FR-017).
pub struct Setting {
    pub id: Uuid,
    pub student: Uuid,
    pub preference: Preference,
    pub actor: Uuid,
}

pub fn settings(r: &Rows, ids: &mut Ids) -> Vec<Setting> {
    let units = [
        Preference {
            unit: Unit::Eighth,
            size: 3,
        },
        Preference {
            unit: Unit::Verses,
            size: 4,
        },
    ];
    let mut seen = std::collections::HashSet::new();
    r.progress
        .iter()
        .filter(|l| seen.insert(l.student))
        // The guardian's and the student's own pupils keep the page, so their maps have something to show.
        .skip(2)
        .zip(units)
        .map(|(l, preference)| Setting {
            id: ids.id(),
            student: l.student,
            preference,
            actor: l.actor,
        })
        .collect()
}

/// What a teacher tells a family for the current term (029 FR-028).
pub struct Note {
    pub id: Uuid,
    pub student: Uuid,
    pub term: Uuid,
    pub feedback: &'static str,
    pub home_activity: &'static str,
    pub actor: Uuid,
}

/// The school's absence deduction and the notes of the pupils the guardian and student personas see.
#[derive(Default)]
pub struct Report {
    /// The id of the settings row, and the points.
    pub deduction: Option<(Uuid, i16)>,
    pub notes: Vec<Note>,
}

pub fn report(r: &Rows, ids: &mut Ids) -> Report {
    let texts = [
        (
            "تحسّن في ربط الآيات، وتبقى مراجعة الأحكام عند الوقف.",
            "استمعوا معه إلى الصفحة المحفوظة مرّة قبل النوم.",
        ),
        (
            "مواظبة طيّبة وحفظ ثابت.",
            "اطلبوا منها تسميع السورة على أحد أفراد الأسرة.",
        ),
    ];
    let term = r
        .terms
        .iter()
        .find(|t| t.range.0 <= ANCHOR && ANCHOR < t.range.1)
        .map(|t| t.id);
    let mut seen = std::collections::HashSet::new();
    let notes = term.map_or_else(Vec::new, |term| {
        r.progress
            .iter()
            .filter(|l| seen.insert(l.student))
            .zip(texts)
            .map(|(l, (feedback, home_activity))| Note {
                id: ids.id(),
                student: l.student,
                term,
                feedback,
                home_activity,
                actor: l.actor,
            })
            .collect()
    });
    Report {
        deduction: Some((ids.id(), 2)),
        notes,
    }
}

/// An exercise of a group, due `days_before` the anchor week's first day, and who handed it in.
pub struct Exercise {
    pub id: Uuid,
    pub group: Uuid,
    pub title: &'static str,
    pub subject: &'static str,
    pub days_before: i64,
    /// `(row id, pupil, days before)` each handed it in.
    pub handins: Vec<(Uuid, Uuid, i64)>,
    pub actor: Uuid,
}

/// Three exercises for the group of the guardian persona's first child: handed in on time, handed in
/// late, and one the persona's child still owes.
pub fn homework(r: &Rows, ids: &mut Ids) -> Vec<Exercise> {
    let Some(&child) = r.guardian_persona.as_ref().and_then(|g| g.1.first()) else {
        return Vec::new();
    };
    let Some(group) = r
        .enrolments
        .iter()
        .find(|e| e.student == child && e.ends_on.is_none())
        .map(|e| e.group)
    else {
        return Vec::new();
    };
    let Some(actor) = teacher_of(r, child) else {
        return Vec::new();
    };
    let mates: Vec<Uuid> = r
        .enrolments
        .iter()
        .filter(|e| e.group == group && e.ends_on.is_none() && e.student != child)
        .map(|e| e.student)
        .take(6)
        .collect();
    // (title, subject, due, days before of each hand-in, whether the persona's child handed it in)
    [
        ("تمارين الجمع والطرح", "الرياضيات", 12, 13, true),
        ("إعراب الجملة الاسمية", "اللغة العربية", 7, 5, true),
        ("تلخيص قصة قصيرة", "اللغة العربية", 2, 2, false),
    ]
    .into_iter()
    .map(|(title, subject, days_before, handed, own)| Exercise {
        id: ids.id(),
        group,
        title,
        subject,
        days_before,
        handins: own
            .then_some(child)
            .into_iter()
            .chain(mates.iter().copied())
            .map(|s| (ids.id(), s, handed))
            .collect(),
        actor,
    })
    .collect()
}

/// The month goals of the pupils who have a note: `(row id, pupil, new, revision, teacher)`.
pub fn goals(report: &Report, ids: &mut Ids) -> Vec<(Uuid, Uuid, i16, i16, Uuid)> {
    report
        .notes
        .iter()
        .map(|n| (ids.id(), n.student, 3, 1, n.actor))
        .collect()
}

/// Whether every mark recorded for the pupil that day is an absence (spec: no recitation then).
fn missed(r: &Rows, student: Uuid, days_before: i64) -> bool {
    let date = ANCHOR - chrono::Duration::days(days_before);
    let marks: Vec<_> = r
        .attendance
        .registers
        .iter()
        .filter(|reg| reg.date == date)
        .flat_map(|reg| reg.marks.iter().filter(|m| m.student == student))
        .collect();
    !marks.is_empty()
        && marks
            .iter()
            .all(|m| m.mark == "absent" || m.mark == "excused")
}

/// The membership of the teacher of the pupil's first group, else the teacher persona's.
fn teacher_of(r: &Rows, student: Uuid) -> Option<Uuid> {
    let group = r
        .enrolments
        .iter()
        .find(|e| e.student == student && e.ends_on.is_none())?
        .group;
    let teacher = r.groups.iter().find(|g| g.id == group)?.teacher;
    let membership_of = |staff: Uuid| {
        let person = r.staff.iter().find(|s| s.id == staff)?.person;
        r.memberships
            .iter()
            .find(|m| m.person == person && m.role == "teacher")
            .map(|m| m.id)
    };
    membership_of(teacher).or_else(|| r.teacher_persona.and_then(membership_of))
}

pub fn build(r: &Rows, ids: &mut Ids) -> Vec<Lesson> {
    let mut pupils: Vec<Uuid> = r
        .guardian_persona
        .iter()
        .flat_map(|g| g.1.iter().copied())
        .collect();
    pupils.extend(r.student_persona);
    let first = r.groups[FIRST_A].id;
    pupils.extend(
        r.enrolments
            .iter()
            .filter(|e| e.group == first && e.ends_on.is_none())
            .map(|e| e.student)
            .take(5),
    );
    let mut seen = std::collections::HashSet::new();
    pupils.retain(|s| seen.insert(*s));

    // (days before the anchor, passage, kind, mark, errors, prompts, target, done)
    let plan = [
        (18, page(604), "new", Some(18), 0, 0, 10, 10),
        (11, page(603), "new", Some(12), 3, 2, 10, 6),
        (7, verses(67, 4, 7), "recent", Some(19), 0, 0, 10, 5),
        (4, verses(67, 8, 11), "new", None, 1, 0, 8, 0),
        (3, page(604), "distant", Some(16), 1, 1, 0, 0),
    ];
    let mut lessons = Vec::new();
    for (p, student) in pupils.into_iter().enumerate() {
        let Some(actor) = teacher_of(r, student) else {
            continue;
        };
        for (days, passage, kind, mark, errors, prompts, target, done) in plan.iter().skip(p % 2) {
            let mut days_before: i64 = *days;
            while missed(r, student, days_before) {
                days_before += 1;
            }
            let Some(passage) = *passage else { continue };
            let practice = (*done > 0).then(|| (ids.id(), *done));
            lessons.push(Lesson {
                id: ids.id(),
                student,
                passage,
                days_before,
                kind,
                mark: *mark,
                errors: *errors,
                prompts: *prompts,
                target: *target,
                practice,
                actor,
            });
        }
    }
    history(r, ids, &mut lessons);
    lessons
}

/// The longer history of the pupils the guardian and student personas see, so their maps are not empty:
/// the last pages of juz 30 and 29, most held, some to revise, most with repetitions assigned.
fn history(r: &Rows, ids: &mut Ids, lessons: &mut Vec<Lesson>) {
    let mut pupils: Vec<Uuid> = r
        .guardian_persona
        .iter()
        .filter_map(|g| g.1.first().copied())
        .collect();
    pupils.extend(r.student_persona);
    pupils.dedup();
    for student in pupils {
        let Some(actor) = teacher_of(r, student) else {
            continue;
        };
        // Pages 602 down to 566; 603 and 604 are in the plan above.
        for (n, number) in (566..=602_u32).rev().enumerate() {
            let Some(passage) = page(number) else {
                continue;
            };
            let mut days_before = i64::try_from(n % 12).unwrap_or(0) + 1;
            while missed(r, student, days_before) {
                days_before += 1;
            }
            let (mark, errors, prompts) = match n % 9 {
                4 => (12, 3, 2),
                1 | 7 => (16, 1, 0),
                _ => (19, 0, 0),
            };
            let (target, done) = match n % 5 {
                0 => (10, 7),
                1 | 3 => (10, 10),
                2 => (10, 9),
                _ => (0, 0),
            };
            lessons.push(Lesson {
                id: ids.id(),
                student,
                passage,
                days_before,
                kind: if n % 3 == 0 { "distant" } else { "recent" },
                mark: Some(mark),
                errors,
                prompts,
                target,
                practice: (done > 0).then(|| (ids.id(), done)),
                actor,
            });
        }
    }
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    for l in &r.progress {
        let date = ANCHOR - chrono::Duration::days(l.days_before);
        let at = ts(date, "10:00:00");
        let (from, to) = (i32::try_from(l.passage.from)?, i32::try_from(l.passage.to)?);
        tx.execute(
            "INSERT INTO public.progress_lessons (school_id, id, root_id, student_id, from_pos, to_pos, taught_on, kind, \
                 mark, errors, prompts, target, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13::text::timestamptz)",
            &[&SCHOOL, &l.id, &l.student, &from, &to, &date, &l.kind, &l.mark, &l.errors, &l.prompts, &l.target, &l.actor, &at],
        )
        .await?;
        if let Some((id, count)) = l.practice {
            tx.execute(
                "INSERT INTO public.progress_practice (school_id, id, lesson_root_id, count, practised_on, actor_membership_id, recorded_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz)",
                &[&SCHOOL, &id, &l.id, &count, &date, &l.actor, &at],
            )
            .await?;
        }
    }
    for s in &r.progress_settings {
        let (unit, size) = (
            i16::from(s.preference.unit.number()),
            i16::try_from(s.preference.size)?,
        );
        tx.execute(
            "INSERT INTO public.progress_preferences (school_id, id, student_id, unit, verse_group_size, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz)",
            &[&SCHOOL, &s.id, &s.student, &unit, &size, &s.actor, &ts(ANCHOR - chrono::Duration::days(30), "10:00:00")],
        )
        .await?;
    }
    if let Some((id, points)) = r.progress_report.deduction {
        tx.execute(
            "INSERT INTO public.progress_settings (school_id, id, deduction, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
            &[&SCHOOL, &id, &points, &r.director, &ts(ANCHOR - chrono::Duration::days(60), "10:00:00")],
        )
        .await?;
    }
    for e in &r.progress_homework {
        let due = ANCHOR - chrono::Duration::days(e.days_before);
        tx.execute(
            "INSERT INTO public.progress_exercises (school_id, id, root_id, group_id, title, subject, due_on, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $2, $3, $4, $5, $6, $7, $8::text::timestamptz)",
            &[&SCHOOL, &e.id, &e.group, &e.title, &e.subject, &due, &e.actor, &ts(due - chrono::Duration::days(5), "10:00:00")],
        )
        .await?;
        for (id, student, days_before) in &e.handins {
            tx.execute(
                "INSERT INTO public.progress_handins (school_id, id, exercise_root_id, student_id, received, actor_membership_id, recorded_at) \
                 VALUES ($1, $2, $3, $4, true, $5, $6::text::timestamptz)",
                &[&SCHOOL, id, &e.id, student, &e.actor, &ts(ANCHOR - chrono::Duration::days(*days_before), "11:00:00")],
            )
            .await?;
        }
    }
    for (id, student, new, revision, actor) in &r.progress_goals {
        tx.execute(
            "INSERT INTO public.progress_goals (school_id, id, student_id, period_kind, new_target, revision_target, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $3, 'month', $4, $5, $6, $7::text::timestamptz)",
            &[&SCHOOL, id, student, new, revision, actor, &ts(ANCHOR - chrono::Duration::days(20), "10:00:00")],
        )
        .await?;
    }
    for n in &r.progress_report.notes {
        tx.execute(
            "INSERT INTO public.progress_notes (school_id, id, student_id, term_id, feedback, home_activity, actor_membership_id, recorded_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::timestamptz)",
            &[&SCHOOL, &n.id, &n.student, &n.term, &n.feedback, &n.home_activity, &n.actor, &ts(ANCHOR - chrono::Duration::days(2), "10:00:00")],
        )
        .await?;
    }
    Ok(())
}
