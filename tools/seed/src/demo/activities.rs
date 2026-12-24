//! The school activities of the demo school (feature 047): one outing coming up with mixed answers
//! and one that has passed. The answers are those the office took by phone or at the desk; no
//! invitation is sent yet.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Activity {
    pub id: Uuid,
    name: &'static str,
    place: &'static str,
    /// Days after the anchor; negative is past.
    day: i64,
    description: &'static str,
    bring: &'static str,
    /// (student, the guardian who answered, agrees) in roll order.
    students: Vec<(Uuid, Option<Uuid>, Option<bool>)>,
    /// (row id, person, kind, accepted).
    supervisors: Vec<(Uuid, Uuid, &'static str, Option<bool>)>,
    answer_ids: Vec<Uuid>,
    reply_ids: Vec<Uuid>,
}

/// The pupils of the first two classes, each once, the guardian persona's children first.
fn pupils(r: &Rows, groups: &[usize]) -> Vec<Uuid> {
    let mut found: Vec<Uuid> = r.guardian_persona.as_ref().map(|(_, children)| children.clone()).unwrap_or_default();
    for g in groups.iter().filter_map(|i| r.groups.get(*i)) {
        for e in r.enrolments.iter().filter(|e| e.group == g.id && e.ends_on.is_none()) {
            if !found.contains(&e.student) {
                found.push(e.student);
            }
        }
    }
    found.retain(|s| r.students.iter().any(|x| x.id == *s && x.status == "enrolled" && !x.adult));
    found
}

fn guardian_of(r: &Rows, student: Uuid) -> Option<Uuid> {
    r.links.iter().filter(|l| l.student == student && l.verified && l.ends_on.is_none()).min_by_key(|l| l.priority).map(|l| l.guardian)
}

pub fn build(r: &Rows, ids: &mut Ids) -> Vec<Activity> {
    let teacher = r.teacher_persona.and_then(|staff| r.staff.iter().find(|s| s.id == staff)).map(|s| s.person);
    let colleague = r.staff.iter().map(|s| s.person).find(|p| Some(*p) != teacher);
    let parent = r.guardian_persona.as_ref().map(|(person, _)| *person);
    [
        ("زيارة الحديقة النباتية", "الحديقة النباتية بالحامة", 9, "جولة مع مرشد الحديقة ودرس قصير عن النباتات.", "قبعة وقارورة ماء ولمجة.", [0usize, 1]),
        ("زيارة المكتبة العمومية", "المكتبة العمومية", -12, "حصة قراءة وتعريف بإعارة الكتب.", "محفظة خفيفة.", [1, 2]),
    ]
    .into_iter()
    .map(|(name, place, day, description, bring, groups)| {
        let past = day < 0;
        let students: Vec<_> = pupils(r, &groups)
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                // Mostly approved; a few declined and, for the one to come, a few still waiting.
                let answer = match i % 7 {
                    3 => Some(false),
                    5 | 6 if !past => None,
                    _ => Some(true),
                };
                (s, guardian_of(r, s), answer)
            })
            .collect();
        let supervisors: Vec<_> = [
            (teacher, "teacher", Some(true)),
            (colleague, "teacher", past.then_some(true)),
            (parent, "guardian", if past { Some(true) } else { None }),
        ]
        .into_iter()
        .filter_map(|(person, kind, accepted)| person.map(|p| (ids.id(), p, kind, accepted)))
        .collect();
        let answer_ids = students.iter().map(|_| ids.id()).collect();
        let reply_ids = supervisors.iter().map(|_| ids.id()).collect();
        Activity { id: ids.id(), name, place, day, description, bring, students, supervisors, answer_ids, reply_ids }
    })
    .collect()
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    for a in &r.activities {
        let day = ANCHOR + chrono::Duration::days(a.day);
        let reply_by = day - chrono::Duration::days(2);
        let made = ts(day - chrono::Duration::days(12), "09:00:00");
        let answered = ts(day - chrono::Duration::days(10), "14:30:00");
        tx.execute(
            "INSERT INTO public.activities (id, school_id, name, place, day, starts, ends, description, bring, consent_required, \
                                            reply_by, state, created_by, created_at, published_at) \
             VALUES ($1, $2, $3, $4, $5, '09:00', '12:30', $6, $7, true, $8, 'published', $9, $10::text::timestamptz, $10::text::timestamptz)",
            &[&a.id, &SCHOOL, &a.name, &a.place, &day, &a.description, &a.bring, &reply_by, &r.director, &made],
        )
        .await?;
        for ((student, guardian, answer), answer_id) in a.students.iter().zip(&a.answer_ids) {
            tx.execute(
                "INSERT INTO public.activity_students (school_id, activity_id, student_id, added_by, added_at) VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
                &[&SCHOOL, &a.id, student, &r.director, &made],
            )
            .await?;
            if let Some(agrees) = answer {
                tx.execute(
                    "INSERT INTO public.activity_answers (id, school_id, activity_id, student_id, round, answer, guardian_id, recorded_by, channel, at) \
                     VALUES ($1, $2, $3, $4, 1, $5, $6, $7, 'phone', $8::text::timestamptz)",
                    &[answer_id, &SCHOOL, &a.id, student, &if *agrees { "agree" } else { "decline" }, guardian, &r.director, &answered],
                )
                .await?;
            }
        }
        for ((row, person, kind, accepted), reply_id) in a.supervisors.iter().zip(&a.reply_ids) {
            tx.execute(
                "INSERT INTO public.activity_supervisors (id, school_id, activity_id, person_id, kind, added_by, added_at, asked_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz, $7::text::timestamptz)",
                &[row, &SCHOOL, &a.id, person, kind, &r.director, &made],
            )
            .await?;
            if let Some(accepted) = accepted {
                tx.execute(
                    "INSERT INTO public.activity_supervisor_replies (id, school_id, supervisor_id, round, accepted, recorded_by, at) \
                     VALUES ($1, $2, $3, 1, $4, $5, $6::text::timestamptz)",
                    &[reply_id, &SCHOOL, row, accepted, &r.director, &answered],
                )
                .await?;
            }
        }
        for kind in ["created", "published"] {
            tx.execute(
                "INSERT INTO public.activity_events (school_id, activity_id, kind, actor_id, at) VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
                &[&SCHOOL, &a.id, &kind, &r.director, &made],
            )
            .await?;
        }
    }
    Ok(())
}
