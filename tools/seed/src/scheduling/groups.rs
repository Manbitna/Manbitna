//! The 003 group fixtures (T064; quickstart V6, V7): groups, teaching assignments and memberships for
//! both schools, built from 002's active students (this creates no student). Every name and date is
//! invented; the assignments and the memberships start today in each school's time zone, so the data
//! never goes stale and every roster is today's.
//!
//! ```text
//! مدرسة السدر   «الأولى أ» (full-time, أمينة, 25 students, capacity 30), «الثانية ب» (full-time, هالة
//!               المنصوري, the second teacher: 12 students including سلمى, capacity 15), «الثالثة أ»
//!               (full-time, أمينة, 10 students, capacity 10: full, so the next add needs a reason),
//!               «العربية للمبتدئين» (Arabic, خالد, 8, capacity 12) and «حلقة القرآن» (Qur'an circle,
//!               سعيد, 8, capacity 12). The students overlap across groups on purpose: a student may
//!               attend several groups at once (FR-010).
//! مدرسة النور   «الفوج الأول» (يوسف, 8 students, capacity 10) and «الفوج الثاني» (يوسف, 6, capacity 8).
//! ```
//!
//! The second teacher's staff stint is written here (she is 002's `teacher2` account, with no staff row
//! until this story needs one). Written as the owner, one transaction per school.

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::calendar::ids as cal;
use super::staff::ids as staff;
use crate::students::ids as people;
use crate::{Result, ids as base};

/// Fixed ids of the group fixtures, UUIDv7-shaped, in a range no other fixture uses.
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | (0xC_0000 + n))
    }

    pub const STAFF_SIDR_HALA: Uuid = id(0x01);

    pub const SIDR_FIRST_A: Uuid = id(0x11);
    pub const SIDR_SECOND_B: Uuid = id(0x12);
    pub const SIDR_THIRD_A: Uuid = id(0x13);
    pub const SIDR_ARABIC_BEGINNERS: Uuid = id(0x14);
    pub const SIDR_QURAN_CIRCLE: Uuid = id(0x15);

    pub const NOUR_FIRST: Uuid = id(0x31);
    pub const NOUR_SECOND: Uuid = id(0x32);
}

/// One group: where it belongs, its teacher and which of the school's students (by position in the
/// school-number order, the second teacher's group also takes سلمى) it holds.
struct Group {
    id: Uuid,
    programme: Uuid,
    label: &'static str,
    capacity: i32,
    teacher: Uuid,
    /// Positions in the ordered list of the school's students, without سلمى.
    members: std::ops::Range<usize>,
    /// Extra positions (a group of the second teacher takes the first five again).
    also: std::ops::Range<usize>,
    with_salma: bool,
}

struct School {
    id: Uuid,
    created_by: Uuid,
    timezone: &'static str,
    term: Uuid,
    groups: Vec<Group>,
}

pub async fn load(client: &mut tokio_postgres::Client) -> Result<()> {
    let sidr = School {
        id: base::SIDR,
        created_by: base::MEMBERSHIP_SIDR_DIRECTOR,
        timezone: "Africa/Algiers",
        term: cal::SIDR_TERM_1,
        groups: vec![
            Group { id: ids::SIDR_FIRST_A, programme: cal::SIDR_FULL_TIME, label: "الأولى أ", capacity: 30, teacher: staff::STAFF_SIDR_AMINA, members: 0..25, also: 0..0, with_salma: false },
            Group { id: ids::SIDR_SECOND_B, programme: cal::SIDR_FULL_TIME, label: "الثانية ب", capacity: 15, teacher: ids::STAFF_SIDR_HALA, members: 25..31, also: 0..5, with_salma: true },
            Group { id: ids::SIDR_THIRD_A, programme: cal::SIDR_FULL_TIME, label: "الثالثة أ", capacity: 10, teacher: staff::STAFF_SIDR_AMINA, members: 5..15, also: 0..0, with_salma: false },
            Group { id: ids::SIDR_ARABIC_BEGINNERS, programme: cal::SIDR_ARABIC, label: "العربية للمبتدئين", capacity: 12, teacher: staff::STAFF_SIDR_KHALED, members: 10..18, also: 0..0, with_salma: false },
            Group { id: ids::SIDR_QURAN_CIRCLE, programme: cal::SIDR_QURAN, label: "حلقة القرآن", capacity: 12, teacher: staff::STAFF_SIDR_SAID, members: 18..26, also: 0..0, with_salma: false },
        ],
    };
    let nour = School {
        id: base::NOUR,
        created_by: base::MEMBERSHIP_NOUR_DIRECTOR,
        timezone: "Europe/Paris",
        term: cal::NOUR_TERM_1,
        groups: vec![
            Group { id: ids::NOUR_FIRST, programme: cal::NOUR_PROGRAMME, label: "الفوج الأول", capacity: 10, teacher: staff::STAFF_NOUR_YUSUF, members: 0..8, also: 0..0, with_salma: false },
            Group { id: ids::NOUR_SECOND, programme: cal::NOUR_PROGRAMME, label: "الفوج الثاني", capacity: 8, teacher: staff::STAFF_NOUR_YUSUF, members: 6..12, also: 0..0, with_salma: false },
        ],
    };
    for school in [&sidr, &nour] {
        let tx = client.transaction().await?;
        write(&tx, school).await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn write(tx: &Transaction<'_>, s: &School) -> Result<()> {
    let today: NaiveDate = tx.query_one("SELECT (now() AT TIME ZONE $1)::date", &[&s.timezone]).await?.get(0);

    if s.id == base::SIDR {
        // The second teacher, from 002's fixtures: a regular stint, no declared availability.
        tx.execute(
            "INSERT INTO public.staff (id, school_id, person_id, kind, title, starts_on, created_by) \
             VALUES ($1, $2, $3, 'regular', $4, $5, $6)",
            &[&ids::STAFF_SIDR_HALA, &s.id, &people::PERSON_SIDR_TEACHER2, &"معلّمة الصف الثاني", &(today - chrono::Duration::days(60)), &s.created_by],
        )
        .await?;
    }

    // 002's active students of the school, in school-number order; سلمى is placed on purpose.
    let students: Vec<Uuid> = tx
        .query(
            "SELECT id FROM public.students WHERE school_id = $1 AND status = 'enrolled' ORDER BY school_number, id",
            &[&s.id],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let others: Vec<Uuid> = students.iter().copied().filter(|id| *id != people::STUDENT_SALMA).collect();

    for g in &s.groups {
        tx.execute(
            "INSERT INTO public.groups (id, school_id, programme_id, term_id, label, capacity, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[&g.id, &s.id, &g.programme, &s.term, &g.label, &g.capacity, &s.created_by],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, $4, $5)",
            &[&s.id, &g.id, &g.teacher, &today, &s.created_by],
        )
        .await?;
        let mut members: Vec<Uuid> = Vec::new();
        if g.with_salma && s.id == base::SIDR {
            members.push(people::STUDENT_SALMA);
        }
        members.extend(g.members.clone().filter_map(|i| others.get(i).copied()));
        members.extend(g.also.clone().filter_map(|i| others.get(i).copied()));
        tx.execute(
            "INSERT INTO public.group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
             SELECT app.uuid_v7(), $1, $2, m, $3, $4 FROM unnest($5::uuid[]) AS m",
            &[&s.id, &g.id, &today, &s.created_by, &members],
        )
        .await?;
    }

    // One published activity per school (047), so the isolation suites have rows in every table.
    let activity = Uuid::from_u128(s.term.as_u128() + 0x3000);
    tx.execute(
        "INSERT INTO public.activities (id, school_id, name, place, day, starts, ends, consent_required, reply_by, state, published_at, created_by) \
         VALUES ($1, $2, 'زيارة المكتبة', 'المكتبة العمومية', $3, '09:00', '11:00', true, $3, 'published', now(), $4)",
        &[&activity, &s.id, &(today + chrono::Duration::days(14)), &s.created_by],
    )
    .await?;
    let going: Vec<Uuid> = others.iter().copied().take(2).collect();
    tx.execute(
        "INSERT INTO public.activity_students (school_id, activity_id, student_id, added_by) SELECT $1, $2, m, $3 FROM unnest($4::uuid[]) AS m",
        &[&s.id, &activity, &s.created_by, &going],
    )
    .await?;
    // One past report of an absence per school (059), so the isolation suites have rows in every table.
    if let Some(first) = going.last() {
        tx.execute(
            "INSERT INTO public.pupil_absence_notices (id, school_id, notice_id, version, student_id, starts_on, ends_on, category, channel, actor_id) \
             SELECT x.id, $1, x.id, 1, $2, $3::date, $3::date + 1, 'travel', 'desk', $4 FROM app.uuid_v7() AS x (id)",
            &[&s.id, first, &(today - chrono::Duration::days(30)), &s.created_by],
        )
        .await?;
    }
    let supervisor: Uuid = tx
        .query_one(
            "INSERT INTO public.activity_supervisors (school_id, activity_id, person_id, kind, added_by) \
             SELECT $1, $2, person_id, 'staff', id FROM public.memberships WHERE id = $3 RETURNING id",
            &[&s.id, &activity, &s.created_by],
        )
        .await?
        .get(0);
    if let Some(first) = going.first() {
        tx.execute(
            "INSERT INTO public.activity_answers (id, school_id, activity_id, student_id, round, answer, recorded_by, channel) \
             VALUES (app.uuid_v7(), $1, $2, $3, 1, 'agree', $4, 'desk')",
            &[&s.id, &activity, first, &s.created_by],
        )
        .await?;
    }
    tx.execute(
        "INSERT INTO public.activity_supervisor_replies (id, school_id, supervisor_id, round, accepted, recorded_by) \
         VALUES (app.uuid_v7(), $1, $2, 1, true, $3)",
        &[&s.id, &supervisor, &s.created_by],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.activity_events (school_id, activity_id, kind, actor_id) VALUES ($1, $2, 'published', $3)",
        &[&s.id, &activity, &s.created_by],
    )
    .await?;
    Ok(())
}
