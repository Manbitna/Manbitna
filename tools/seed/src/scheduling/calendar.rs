//! The 003 calendar fixtures (T034; quickstart "Setup"): academic years, terms, programmes, rooms and
//! a draft holiday, for both schools.
//!
//! ```text
//! مدرسة السدر   one academic year with three terms covering today, a five-day holiday as a DRAFT
//!               exception dated in the future (publishing it is quickstart V2, in US5), programmes
//!               full-time (default days), Arabic (Saturday and Monday) and Qur'an circle
//!               (Wednesday and Saturday), rooms غرفة ١ to غرفة ٣ and قاعة القرآن.
//! مدرسة النور   one academic year with two terms, one programme, one room and a draft closure.
//! ```
//!
//! Ranges are half-open (`ends_on` is the first day not covered). The rows are written as the owner
//! (its policy needs no request context), one transaction per school.

use chrono::NaiveDate;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

use crate::{Result, ids as base};

/// Fixed ids of the calendar fixtures, UUIDv7-shaped, in a range no other fixture uses.
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | (0xA_0000 + n))
    }

    pub const SIDR_YEAR: Uuid = id(0x01);
    pub const SIDR_TERM_1: Uuid = id(0x02);
    pub const SIDR_TERM_2: Uuid = id(0x03);
    pub const SIDR_TERM_3: Uuid = id(0x04);
    pub const SIDR_HOLIDAY_DRAFT: Uuid = id(0x05);
    pub const SIDR_FULL_TIME: Uuid = id(0x06);
    pub const SIDR_ARABIC: Uuid = id(0x07);
    pub const SIDR_QURAN: Uuid = id(0x08);
    pub const SIDR_ROOM_1: Uuid = id(0x09);
    pub const SIDR_ROOM_2: Uuid = id(0x0a);
    pub const SIDR_ROOM_3: Uuid = id(0x0b);
    pub const SIDR_ROOM_QURAN: Uuid = id(0x0c);

    pub const NOUR_YEAR: Uuid = id(0x21);
    pub const NOUR_TERM_1: Uuid = id(0x22);
    pub const NOUR_TERM_2: Uuid = id(0x23);
    pub const NOUR_CLOSURE_DRAFT: Uuid = id(0x24);
    pub const NOUR_PROGRAMME: Uuid = id(0x25);
    pub const NOUR_ROOM: Uuid = id(0x26);
}

struct Calendar {
    school: Uuid,
    created_by: Uuid,
    campus: Uuid,
    timezone: &'static str,
    year: (Uuid, &'static str),
    /// (id, label, first day offset, exclusive end offset) from the year's start.
    terms: Vec<(Uuid, &'static str, i64, i64)>,
    /// (id, kind, label, programme, first day offset from today, days).
    exception: (Uuid, &'static str, &'static str, i64, i64),
    /// (id, name, teaching days).
    programmes: Vec<(Uuid, &'static str, Option<Vec<i16>>)>,
    rooms: Vec<(Uuid, &'static str)>,
}

/// Days before today that the fixture year starts, and the year's length.
const YEAR_BEFORE: i64 = 90;
const YEAR_LENGTH: i64 = 365;

/// `daylight_saving`: Nour's first term runs until two weeks past the next daylight-saving change of Europe/Paris, so
/// that its groups are in a term that holds the special timetable of `timetable.rs` (T090). Without it the term is
/// 200 days from the start of the year, as before.
pub async fn load(client: &mut Client, daylight_saving: bool) -> Result<()> {
    let sidr = Calendar {
        school: base::SIDR,
        created_by: base::MEMBERSHIP_SIDR_DIRECTOR,
        campus: base::CAMPUS_SIDR,
        timezone: "Africa/Algiers",
        year: (ids::SIDR_YEAR, "2026/2027"),
        terms: vec![
            (ids::SIDR_TERM_1, "الفصل الأول", 0, 150),
            (ids::SIDR_TERM_2, "الفصل الثاني", 150, 240),
            (ids::SIDR_TERM_3, "الفصل الثالث", 240, YEAR_LENGTH),
        ],
        exception: (ids::SIDR_HOLIDAY_DRAFT, "holiday", "عطلة الخريف", 21, 5),
        programmes: vec![
            (ids::SIDR_FULL_TIME, "الأقسام الكاملة", None),
            (ids::SIDR_ARABIC, "العربية", Some(vec![6, 1])),
            (ids::SIDR_QURAN, "حلقة القرآن", Some(vec![3, 6])),
        ],
        rooms: vec![
            (ids::SIDR_ROOM_1, "غرفة ١"),
            (ids::SIDR_ROOM_2, "غرفة ٢"),
            (ids::SIDR_ROOM_3, "غرفة ٣"),
            (ids::SIDR_ROOM_QURAN, "قاعة القرآن"),
        ],
    };
    let nour_split = if daylight_saving {
        let today: NaiveDate = client.query_one("SELECT (now() AT TIME ZONE 'Europe/Paris')::date", &[]).await?.get(0);
        let change = super::timetable::next_dst_change(today);
        (change - (today - chrono::Duration::days(YEAR_BEFORE)) + chrono::Duration::days(14)).num_days().max(200)
    } else {
        200
    };
    let nour = Calendar {
        school: base::NOUR,
        created_by: base::MEMBERSHIP_NOUR_DIRECTOR,
        campus: base::CAMPUS_NOUR,
        timezone: "Europe/Paris",
        year: (ids::NOUR_YEAR, "2026/2027"),
        terms: vec![(ids::NOUR_TERM_1, "الفصل الأول", 0, nour_split), (ids::NOUR_TERM_2, "الفصل الثاني", nour_split, YEAR_LENGTH)],
        exception: (ids::NOUR_CLOSURE_DRAFT, "closure", "إغلاق للصيانة", 14, 2),
        programmes: vec![(ids::NOUR_PROGRAMME, "الأقسام الكاملة", None)],
        rooms: vec![(ids::NOUR_ROOM, "قاعة ١")],
    };
    for school in [&sidr, &nour] {
        let tx = client.transaction().await?;
        write(&tx, school).await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn write(tx: &Transaction<'_>, c: &Calendar) -> Result<()> {
    let today: NaiveDate = tx.query_one("SELECT (now() AT TIME ZONE $1)::date", &[&c.timezone]).await?.get(0);
    let day = |offset: i64| today + chrono::Duration::days(offset);
    let year_start = day(-YEAR_BEFORE);

    tx.execute(
        "INSERT INTO public.academic_years (id, school_id, label, starts_on, ends_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
        &[&c.year.0, &c.school, &c.year.1, &year_start, &(year_start + chrono::Duration::days(YEAR_LENGTH)), &c.created_by],
    )
    .await?;
    for (id, label, from, to) in &c.terms {
        tx.execute(
            "INSERT INTO public.terms (id, school_id, academic_year_id, label, starts_on, ends_on) VALUES ($1, $2, $3, $4, $5, $6)",
            &[id, &c.school, &c.year.0, label, &(year_start + chrono::Duration::days(*from)), &(year_start + chrono::Duration::days(*to))],
        )
        .await?;
    }
    for (id, name, days) in &c.programmes {
        tx.execute(
            "INSERT INTO public.programmes (id, school_id, name, teaching_days) VALUES ($1, $2, $3, $4)",
            &[id, &c.school, name, days],
        )
        .await?;
    }
    for (id, name) in &c.rooms {
        tx.execute(
            "INSERT INTO public.rooms (id, school_id, campus_id, name) VALUES ($1, $2, $3, $4)",
            &[id, &c.school, &c.campus, name],
        )
        .await?;
    }
    // Feature 021: numbers start at 1 in each school; the second item of a school has no room.
    for (n, kind, room, needs_repair) in [(1, "طاولة", c.rooms.first().map(|r| r.0), false), (2, "حاسوب", None, true)] {
        let id = Uuid::from_u128(c.year.0.as_u128() + 0x1000 + n as u128);
        tx.execute(
            "INSERT INTO public.inventory_items (id, school_id, number, kind, room_id, needs_repair) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&id, &c.school, &n, &kind, &room, &needs_repair],
        )
        .await?;
    }
    // One insurance mark per school (049), so the isolation suites have rows in every table.
    tx.execute(
        "INSERT INTO public.insurance_marks (id, school_id, person_id, insured, set_by) \
         SELECT $1, $2, m.person_id, true, m.id FROM public.memberships m WHERE m.id = $3",
        &[&Uuid::from_u128(c.year.0.as_u128() + 0x3000), &c.school, &c.created_by],
    )
    .await?;
    // One answered suggestion per school (030), so the isolation suites have rows in every table.
    let suggestion = Uuid::from_u128(c.year.0.as_u128() + 0x2000);
    tx.execute("INSERT INTO public.suggestion_participation (school_id) VALUES ($1)", &[&c.school]).await?;
    tx.execute(
        "INSERT INTO public.suggestions (id, school_id, author_person_id, author_role, body, state, version, decided_version) \
         SELECT $1, $2, m.person_id, 'teacher', 'فتح المكتبة في استراحة الظهر يوما في الأسبوع.', 'adopted', 2, 2 \
           FROM public.memberships m WHERE m.id = $3",
        &[&suggestion, &c.school, &c.created_by],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.suggestion_events (school_id, suggestion_id, version, state, explanation, actor_membership_id) \
         VALUES ($1, $2, 2, 'adopted', 'سنفتحها كل ثلاثاء.', $3)",
        &[&c.school, &suggestion, &c.created_by],
    )
    .await?;
    // A draft in the future: publishing it needs the changes story.
    let (id, kind, label, from, days) = c.exception;
    tx.execute(
        "INSERT INTO public.calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, created_by) \
         VALUES ($1, $2, $3::text::public.exception_kind, $4, $5, $6, $7)",
        &[&id, &c.school, &kind, &label, &day(from), &day(from + days), &c.created_by],
    )
    .await?;
    Ok(())
}
