//! The 003 staff fixtures (T049; quickstart V3 to V5): the staff directory of both schools, with
//! weekly availability and a phone number each. Every name, date and number is invented; dates are
//! relative to the day of seeding in each school's time zone.
//!
//! ```text
//! مدرسة السدر   أمينة (regular, a teacher account), هند (regular, no account), خالد (the morning
//!               teacher: Sunday to Tuesday 08:00-12:00), نادية (the leaving teacher: an end date five
//!               weeks ahead), سعيد (the afternoon teacher: 13:00-17:00), يوسف (occasional, with an end
//!               date: the school's administrator, helping for two months) and رشيدة (an external
//!               substitute with no account).
//! مدرسة النور   يوسف as a regular teacher.
//! ```
//!
//! Phone numbers are rows of 002's person-keyed `contact_numbers`, as a number change writes them
//! (a first number: current, unverified); staff have no separate contact table. Written as the
//! owner, one transaction per school.

use chrono::NaiveDate;
use tokio_postgres::Transaction;
use uuid::Uuid;

use crate::{Result, ids as base};

/// Fixed ids of the staff fixtures, UUIDv7-shaped, in a range no other fixture uses.
pub mod ids {
    use uuid::Uuid;

    const fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0000 | (0xB_0000 + n))
    }

    pub const PERSON_SIDR_HIND: Uuid = id(0x01);
    pub const PERSON_SIDR_KHALED: Uuid = id(0x02);
    pub const PERSON_SIDR_NADIA: Uuid = id(0x03);
    pub const PERSON_SIDR_SAID: Uuid = id(0x04);
    pub const PERSON_SIDR_RACHIDA: Uuid = id(0x05);

    pub const STAFF_SIDR_AMINA: Uuid = id(0x11);
    pub const STAFF_SIDR_HIND: Uuid = id(0x12);
    pub const STAFF_SIDR_KHALED: Uuid = id(0x13);
    pub const STAFF_SIDR_NADIA: Uuid = id(0x14);
    pub const STAFF_SIDR_SAID: Uuid = id(0x15);
    pub const STAFF_SIDR_YUSUF: Uuid = id(0x16);
    pub const STAFF_SIDR_RACHIDA: Uuid = id(0x17);
    pub const STAFF_SIDR_DIRECTOR: Uuid = id(0x18);
    pub const STAFF_NOUR_YUSUF: Uuid = id(0x31);
}

/// A new person of the school (a staff member without an account).
struct NewPerson {
    id: Uuid,
    name_ar: &'static str,
    name_latin: &'static str,
}

struct Member {
    id: Uuid,
    person: Uuid,
    kind: &'static str,
    teaching: bool,
    title: Option<&'static str>,
    /// Day offsets from today: the first day of the stint, and the exclusive end if there is one.
    starts: i64,
    ends: Option<i64>,
    ended_reason: Option<&'static str>,
    /// (weekdays, from, to).
    windows: Vec<(Vec<i16>, &'static str, &'static str)>,
    phone: &'static str,
}

struct School {
    id: Uuid,
    created_by: Uuid,
    timezone: &'static str,
    people: Vec<NewPerson>,
    staff: Vec<Member>,
}

const TEACHING_DAYS: [i16; 6] = [7, 1, 2, 3, 4, 6];

/// The day the fixtures' numbers are registered from: before every fixture period, like the memberships.
const NUMBER_SINCE: NaiveDate = NaiveDate::from_ymd_opt(2025, 9, 1).unwrap();

pub async fn load(client: &mut tokio_postgres::Client) -> Result<()> {
    let sidr = School {
        id: base::SIDR,
        created_by: base::MEMBERSHIP_SIDR_DIRECTOR,
        timezone: "Africa/Algiers",
        people: vec![
            NewPerson {
                id: ids::PERSON_SIDR_HIND,
                name_ar: "هند الراشدي",
                name_latin: "Hind Rachidi",
            },
            NewPerson {
                id: ids::PERSON_SIDR_KHALED,
                name_ar: "خالد بن صالح",
                name_latin: "Khaled Bensalah",
            },
            NewPerson {
                id: ids::PERSON_SIDR_NADIA,
                name_ar: "نادية حمدي",
                name_latin: "Nadia Hamdi",
            },
            NewPerson {
                id: ids::PERSON_SIDR_SAID,
                name_ar: "سعيد قدّور",
                name_latin: "Said Guedour",
            },
            NewPerson {
                id: ids::PERSON_SIDR_RACHIDA,
                name_ar: "رشيدة العمراني",
                name_latin: "Rachida Amrani",
            },
        ],
        staff: vec![
            Member {
                id: ids::STAFF_SIDR_AMINA,
                person: base::PERSON_SIDR_AMINA,
                kind: "regular",
                teaching: false,
                title: Some("معلّمة العربية"),
                starts: -90,
                ends: None,
                ended_reason: None,
                windows: vec![(TEACHING_DAYS.to_vec(), "08:00", "16:00")],
                phone: "+213555010001",
            },
            Member {
                id: ids::STAFF_SIDR_HIND,
                person: ids::PERSON_SIDR_HIND,
                kind: "regular",
                teaching: true,
                title: Some("معلّمة الحساب"),
                starts: -60,
                ends: None,
                ended_reason: None,
                windows: vec![],
                phone: "+213555010002",
            },
            Member {
                id: ids::STAFF_SIDR_KHALED,
                person: ids::PERSON_SIDR_KHALED,
                kind: "regular",
                teaching: true,
                title: Some("معلّم الصباح"),
                starts: -60,
                ends: None,
                ended_reason: None,
                windows: vec![(vec![7, 1, 2], "08:00", "12:00")],
                phone: "+213555010003",
            },
            Member {
                id: ids::STAFF_SIDR_NADIA,
                person: ids::PERSON_SIDR_NADIA,
                kind: "regular",
                teaching: true,
                title: Some("معلّمة العلوم"),
                starts: -60,
                ends: Some(35),
                ended_reason: Some("انتقلت إلى مدرسة أخرى"),
                windows: vec![],
                phone: "+213555010004",
            },
            Member {
                id: ids::STAFF_SIDR_SAID,
                person: ids::PERSON_SIDR_SAID,
                kind: "regular",
                teaching: true,
                title: Some("معلّم بعد الظهر"),
                starts: -60,
                ends: None,
                ended_reason: None,
                windows: vec![(TEACHING_DAYS.to_vec(), "13:00", "17:00")],
                phone: "+213555010005",
            },
            Member {
                id: ids::STAFF_SIDR_YUSUF,
                person: base::PERSON_SIDR_YUSUF,
                kind: "occasional",
                teaching: true,
                title: Some("معلّم مساعد"),
                starts: -10,
                ends: Some(60),
                ended_reason: Some("مدة محددة عند الإضافة"),
                windows: vec![],
                phone: "+213555010006",
            },
            Member {
                id: ids::STAFF_SIDR_RACHIDA,
                person: ids::PERSON_SIDR_RACHIDA,
                kind: "external",
                teaching: true,
                title: Some("معلّمة بديلة"),
                starts: 0,
                ends: Some(30),
                ended_reason: Some("مدة محددة عند الإضافة"),
                windows: vec![],
                phone: "+213555010007",
            },
            Member {
                id: ids::STAFF_SIDR_DIRECTOR,
                person: base::PERSON_SIDR_DIRECTOR,
                kind: "regular",
                teaching: false,
                title: Some("مديرة المدرسة"),
                starts: -90,
                ends: None,
                ended_reason: None,
                windows: vec![],
                phone: "+213555010008",
            },
        ],
    };
    let nour = School {
        id: base::NOUR,
        created_by: base::MEMBERSHIP_NOUR_DIRECTOR,
        timezone: "Europe/Paris",
        people: vec![],
        staff: vec![Member {
            id: ids::STAFF_NOUR_YUSUF,
            person: base::PERSON_NOUR_YUSUF,
            kind: "regular",
            teaching: true,
            title: Some("معلّم اللغة العربية"),
            starts: -60,
            ends: None,
            ended_reason: None,
            windows: vec![(vec![1, 2, 3, 4], "09:00", "17:00")],
            phone: "+33755010001",
        }],
    };
    for school in [&sidr, &nour] {
        let tx = client.transaction().await?;
        write(&tx, school).await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn write(tx: &Transaction<'_>, s: &School) -> Result<()> {
    let today: NaiveDate = tx
        .query_one("SELECT (now() AT TIME ZONE $1)::date", &[&s.timezone])
        .await?
        .get(0);
    let day = |offset: i64| today + chrono::Duration::days(offset);

    for p in &s.people {
        db::persons::insert_person(
            tx,
            s.id,
            &db::persons::NewPerson {
                id: p.id,
                name_ar: Some(p.name_ar),
                name_latin: Some(p.name_latin),
                email: None,
            },
        )
        .await?;
    }
    for m in &s.staff {
        tx.execute(
            "INSERT INTO public.staff (id, school_id, person_id, kind, title, starts_on, ends_on, ended_reason, created_by, teaching) \
             VALUES ($1, $2, $3, $4::text::public.staff_kind, $5, $6, $7, $8, $9, $10)",
            &[&m.id, &s.id, &m.person, &m.kind, &m.title, &day(m.starts), &m.ends.map(day), &m.ended_reason, &s.created_by, &m.teaching],
        )
        .await?;
        for (weekdays, from, to) in &m.windows {
            for weekday in weekdays {
                tx.execute(
                    "INSERT INTO public.staff_availability (id, school_id, staff_id, weekday, start_time, end_time, created_by) \
                     VALUES (app.uuid_v7(), $1, $2, $3, $4::text::time, $5::text::time, $6)",
                    &[&s.id, &m.id, weekday, from, to, &s.created_by],
                )
                .await?;
            }
        }
        // The first number of the person, current and unverified, as 002's number change writes it.
        tx.execute(
            "INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, $4, $5)",
            &[&s.id, &m.person, &m.phone, &NUMBER_SINCE, &s.created_by],
        )
        .await?;
    }
    Ok(())
}
