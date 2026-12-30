//! The groups of the template (data-model.md "Template content": Groups): eight groups across the three
//! programmes, each with a teacher, one of them at capacity, with enrolments from the start of term 1.
//!
//! | group | programme | teacher |
//! |---|---|---|
//! | الأولى أ, الثانية أ | full-time | the teacher persona (and the Arabic beginners: three groups) |
//! | الأولى ب, الثانية ب, الثالثة أ | full-time | three other teachers; الثالثة أ is at capacity |
//! | العربية للمبتدئين, العربية المتقدمة | Arabic | the teacher persona; another teacher |
//! | حلقة القرآن | Qur'an | the occasional teacher |
//!
//! Students overlap across groups on purpose (FR-010): a few children of the full-time groups also
//! attend the Qur'an circle. The withdrawn student's enrolment ended the day she withdrew.

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::people::TEACHER_1;
use super::{Enrolment, Group, Ids, Rows, SCHOOL, TERM_1};
use crate::Result;

/// Group sizes of the five full-time groups, youngest children first. The last is the full one.
const FULL_TIME_SIZES: [usize; 5] = [16, 16, 16, 16, 14];
/// The reason written when the withdrawn student's enrolment ended.
pub const WITHDRAWAL_REASON: &str = "انسحب الطالب";

/// Position of each group in `Rows::groups`.
pub const FIRST_A: usize = 0;
pub const THIRD_A: usize = 4;
pub const ARABIC_BEGINNERS: usize = 5;
pub const QURAN_CIRCLE: usize = 7;

pub fn build(r: &mut Rows, ids: &mut Ids) {
    let (full, arabic, quran) = (r.programmes[0].id, r.programmes[1].id, r.programmes[2].id);
    let teacher = |r: &Rows, k: usize| r.staff[TEACHER_1 + k].id;
    // (label, programme, teacher).
    let specs: [(&'static str, Uuid, usize); 8] = [
        ("الأولى أ", full, 0),
        ("الأولى ب", full, 1),
        ("الثانية أ", full, 0),
        ("الثانية ب", full, 2),
        ("الثالثة أ", full, 3),
        ("العربية للمبتدئين", arabic, 0),
        ("العربية المتقدمة", arabic, 4),
        ("حلقة القرآن", quran, 6),
    ];
    let groups: Vec<Group> = specs
        .iter()
        .map(|(label, programme, k)| Group { id: ids.id(), programme: *programme, label, capacity: 0, teacher: teacher(r, *k) })
        .collect();

    // The enrolled children, youngest first.
    let mut kids: Vec<&super::Student> = r.students.iter().filter(|s| s.status == "enrolled" && !s.adult).collect();
    kids.sort_by(|a, b| b.dob.cmp(&a.dob).then_with(|| a.number.cmp(&b.number)));
    let adult = r.students.iter().find(|s| s.adult).map(|s| s.id);
    let withdrawn = r.students.iter().find(|s| s.status == "withdrawn").map(|s| s.id);

    let mut members: Vec<Vec<Uuid>> = vec![Vec::new(); 8];
    let mut at = 0;
    for (g, size) in FULL_TIME_SIZES.iter().enumerate() {
        members[g].extend(kids[at..at + size].iter().map(|s| s.id));
        at += size;
    }
    let rest: Vec<Uuid> = kids[at..].iter().map(|s| s.id).collect();
    let half = rest.len().div_ceil(2);
    members[ARABIC_BEGINNERS].extend(rest[..half].iter().copied());
    members[ARABIC_BEGINNERS].extend(adult);
    if let Some((_, children)) = &r.guardian_persona {
        if let Some(child) = children.first() {
            if !members[ARABIC_BEGINNERS].contains(child) { members[ARABIC_BEGINNERS].push(*child); }
        }
    }
    members[6].extend(rest[half..].iter().copied());
    // The oldest child is on no roster yet: the list's «بلا مجموعة» finds them (002 FR-024).
    members[6].pop();
    // The Qur'an circle: every eighth child of the whole list, whatever the group.
    members[QURAN_CIRCLE].extend(kids.iter().step_by(8).map(|s| s.id));

    let mut groups = groups;
    for (g, group) in groups.iter_mut().enumerate() {
        let n = i32::try_from(members[g].len()).unwrap_or(i32::MAX);
        // One group is full: the next add needs a reason (FR-008).
        group.capacity = if g == THIRD_A { n } else { n + 4 };
    }
    for (g, group) in groups.iter().enumerate() {
        for student in &members[g] {
            r.enrolments.push(Enrolment { id: ids.id(), group: group.id, student: *student, starts_on: TERM_1.0, ends_on: None });
        }
    }
    if let Some(student) = withdrawn {
        r.enrolments.push(Enrolment {
            id: ids.id(),
            group: groups[1].id,
            student,
            starts_on: TERM_1.0,
            ends_on: Some(super::day(2026, 10, 15)),
        });
    }
    // The student persona: the oldest class's first child.
    r.student_persona = members[THIRD_A].first().copied();
    r.groups = groups;
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let term = r.terms[0].id;
    for (index, g) in r.groups.iter().enumerate() {
        let legacy_term = (index != FIRST_A).then_some(term);
        tx.execute(
            "INSERT INTO public.groups (id, school_id, programme_id, term_id, label, capacity, created_by, academic_year_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            &[&g.id, &SCHOOL, &g.programme, &legacy_term, &g.label, &g.capacity, &r.director, &r.year],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, $4, $5)",
            &[&SCHOOL, &g.id, &g.teacher, &TERM_1.0, &r.director],
        )
        .await?;
    }
    // Last year's group, archived: the list's "archived" view (046). No pupil, teacher or lesson.
    tx.execute(
        "INSERT INTO public.groups (id, school_id, programme_id, term_id, label, capacity, created_by, academic_year_id, archived_at) \
         SELECT app.uuid_v7(), $1, $2, NULL, 'التحضيري', 20, $3, $4, $5::text::timestamptz",
        &[&SCHOOL, &r.programmes[0].id, &r.director, &r.year, &"2026-09-01T09:00:00Z"],
    )
    .await?;
    let e_ids: Vec<Uuid> = r.enrolments.iter().map(|e| e.id).collect();
    let e_groups: Vec<Uuid> = r.enrolments.iter().map(|e| e.group).collect();
    let e_students: Vec<Uuid> = r.enrolments.iter().map(|e| e.student).collect();
    let e_from: Vec<NaiveDate> = r.enrolments.iter().map(|e| e.starts_on).collect();
    let e_to: Vec<Option<NaiveDate>> = r.enrolments.iter().map(|e| e.ends_on).collect();
    tx.execute(
        "INSERT INTO public.group_enrolments (id, school_id, group_id, student_id, starts_on, ends_on, ended_reason, created_by) \
         SELECT e.id, $1, e.grp, e.student, e.from_on, e.to_on, CASE WHEN e.to_on IS NULL THEN NULL ELSE $2 END, $3 \
           FROM unnest($4::uuid[], $5::uuid[], $6::uuid[], $7::date[], $8::date[]) AS e(id, grp, student, from_on, to_on)",
        &[&SCHOOL, &WITHDRAWAL_REASON, &r.director, &e_ids, &e_groups, &e_students, &e_from, &e_to],
    )
    .await?;
    Ok(())
}
