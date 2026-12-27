//! The staff of the template (data-model.md "Template content": Staff): twelve people, each with
//! weekly availability and a registered number: the director, an administrator, a finance officer, an
//! office assistant and eight teachers, one of them external and one occasional.
//!
//! The order of `Rows::staff` is part of the contract with `groups` and `personas`: the constants of
//! this module name the positions.

use tokio_postgres::Transaction;

use super::{ANCHOR, Ids, Number, Person, Rows, SCHOOL, StaffRow, TERM_1, day};
use crate::Result;

pub const DIRECTOR: usize = 0;
pub const ADMINISTRATOR: usize = 1;
pub const FINANCE_OFFICER: usize = 2;
pub const OFFICE_ASSISTANT: usize = 3;
/// The first teacher: the teacher persona, with three groups.
pub const TEACHER_1: usize = 4;
/// Teachers are `TEACHER_1..TEACHER_1 + 8`.
pub const TEACHERS: usize = 8;

struct Spec {
    ar: &'static str,
    latin: &'static str,
    title: &'static str,
    kind: &'static str,
    /// `f` or `m`, as the first name reads (feature 012 FR-019).
    form: &'static str,
    /// Weekdays (ISO), from, to.
    window: (&'static [i16], &'static str, &'static str),
}

const WEEK: &[i16] = &[7, 1, 2, 3, 4];

const SPECS: [Spec; 12] = [
    Spec { ar: "نبيلة حداد", latin: "Nabila Haddad", title: "المديرة", kind: "regular", form: "f", window: (WEEK, "08:00", "16:00") },
    Spec { ar: "سمير بوشامة", latin: "Samir Bouchama", title: "إداري", kind: "regular", form: "m", window: (WEEK, "08:00", "16:00") },
    Spec { ar: "حورية خليفي", latin: "Houria Khelifi", title: "مسؤولة المالية", kind: "regular", form: "f", window: (WEEK, "08:30", "15:30") },
    Spec { ar: "منى لعمري", latin: "Mouna Laamri", title: "مساعدة المكتب", kind: "regular", form: "f", window: (WEEK, "08:00", "16:00") },
    Spec { ar: "أمينة بوزيد", latin: "Amina Bouzid", title: "معلّمة العربية", kind: "regular", form: "f", window: (WEEK, "08:00", "16:00") },
    Spec { ar: "خالد بن صالح", latin: "Khaled Bensalah", title: "معلّم الصباح", kind: "regular", form: "m", window: (WEEK, "08:00", "12:30") },
    Spec { ar: "هند راشدي", latin: "Hind Rachidi", title: "معلّمة الحساب", kind: "regular", form: "f", window: (WEEK, "08:00", "13:00") },
    Spec { ar: "سعيد قدّور", latin: "Said Guedour", title: "معلّم العلوم", kind: "regular", form: "m", window: (WEEK, "08:00", "13:00") },
    Spec { ar: "نادية حمدي", latin: "Nadia Hamdi", title: "معلّمة اللغة العربية", kind: "regular", form: "f", window: (&[7, 2, 4], "13:00", "17:00") },
    Spec { ar: "يوسف مراد", latin: "Youssef Mourad", title: "معلّم التربية البدنية", kind: "regular", form: "m", window: (&[1, 3], "08:00", "12:00") },
    Spec { ar: "رشيد زيتوني", latin: "Rachid Zitouni", title: "معلّم حلقة القرآن", kind: "occasional", form: "m", window: (&[1, 3], "13:00", "16:30") },
    Spec { ar: "رشيدة العمراني", latin: "Rachida Amrani", title: "معلّمة بديلة", kind: "external", form: "f", window: (WEEK, "08:00", "12:00") },
];

/// The reason written when a stint has a planned end.
pub const FIXED_TERM_REASON: &str = "مدة محددة عند الإضافة";

pub fn build(r: &mut Rows, ids: &mut Ids) {
    for (i, spec) in SPECS.iter().enumerate() {
        let person = Person { id: ids.id(), name_ar: spec.ar.to_string(), name_latin: spec.latin.to_string(), form_of_address: Some(spec.form) };
        let (starts_on, ends_on) = match spec.kind {
            "occasional" => (TERM_1.0, Some(day(2027, 6, 27))),
            // Ends at anchor + 60 days: the one contract inside the director home's 120-day window (feature 012 FR-043).
            "external" => (TERM_1.0, Some(ANCHOR + chrono::Duration::days(60))),
            _ => (day(2026, 8, 15), None),
        };
        r.staff.push(StaffRow {
            teaching: i >= TEACHER_1,
            id: ids.id(),
            person: person.id,
            kind: spec.kind,
            title: spec.title,
            starts_on,
            ends_on,
            windows: spec.window.0.iter().map(|d| (*d, spec.window.1, spec.window.2)).collect(),
        });
        if i == TEACHER_1 {
            r.staff.last_mut().expect("teacher inserted").windows.push((6, "08:00", "12:00"));
        }
        // Fictional mobile numbers in a run that belongs to no one: +213 555 01 00 NN.
        r.numbers.push(Number { person: person.id, e164: format!("+2135550100{:02}", i + 1), verified: i % 3 != 2 });
        r.persons.push(person);
    }
    for x in OUTSIDE {
        r.persons.push(Person { id: ids.id(), name_ar: x.ar.to_string(), name_latin: x.latin.to_string(), form_of_address: Some("m") });
    }
}

/// Stints for the views the other staff leave empty (046): an employee and a teacher who have left, and
/// an employee whose contract ends soon. Kept out of `Rows::staff`, whose positions the other modules use.
pub struct Outside {
    pub ar: &'static str,
    pub latin: &'static str,
    title: &'static str,
    teaching: bool,
    ends: (i32, u32, u32),
}

pub const OUTSIDE: [Outside; 3] = [
    Outside { ar: "جمال فرحات", latin: "Djamel Ferhat", title: "عون استقبال", teaching: false, ends: (2026, 6, 30) },
    Outside { ar: "مراد شريف", latin: "Mourad Cherif", title: "معلّم رياضيات", teaching: true, ends: (2026, 6, 30) },
    Outside { ar: "فريد قاسي", latin: "Farid Kaci", title: "حارس", teaching: false, ends: (2027, 2, 28) },
];

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    // 057: someone with an address and no invitation yet, so the invite button sends in one tap.
    tx.execute(
        "UPDATE public.persons SET email = 'rachida.amrani@example.test' WHERE school_id = $1 AND name_latin = 'Rachida Amrani'",
        &[&SCHOOL],
    )
    .await?;
    for x in OUTSIDE {
        let person = r.persons.iter().find(|p| p.name_latin == x.latin).expect("built with the staff");
        let ends = day(x.ends.0, x.ends.1, x.ends.2);
        tx.execute(
            "INSERT INTO public.staff (id, school_id, person_id, kind, title, starts_on, ends_on, ended_reason, created_by, teaching) \
             VALUES (app.uuid_v7(), $1, $2, 'regular'::public.staff_kind, $3, $4, $5, 'انتهى العقد', $6, $7)",
            &[&SCHOOL, &person.id, &x.title, &day(2025, 9, 1), &ends, &r.director, &x.teaching],
        )
        .await?;
    }
    for s in &r.staff {
        let reason: Option<&str> = s.ends_on.map(|_| FIXED_TERM_REASON);
        tx.execute(
            "INSERT INTO public.staff (id, school_id, person_id, kind, title, starts_on, ends_on, ended_reason, created_by, teaching) \
             VALUES ($1, $2, $3, $4::text::public.staff_kind, $5, $6, $7, $8, $9, $10)",
            &[&s.id, &SCHOOL, &s.person, &s.kind, &s.title, &s.starts_on, &s.ends_on, &reason, &r.director, &s.teaching],
        )
        .await?;
        for (weekday, from, to) in &s.windows {
            tx.execute(
                "INSERT INTO public.staff_availability (id, school_id, staff_id, weekday, start_time, end_time, created_by) \
                 VALUES (app.uuid_v7(), $1, $2, $3, $4::text::time, $5::text::time, $6)",
                &[&SCHOOL, &s.id, weekday, from, to, &r.director],
            )
            .await?;
        }
    }
    Ok(())
}
