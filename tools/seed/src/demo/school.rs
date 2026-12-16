//! The template school and its calendar (data-model.md "Template content": School, Calendar).
//!
//! «مدرسة النور النموذجية» / "École Nour (démo)": the `sidr` palette and a catalog typeface, Africa/Algiers, DZ,
//! Friday-Saturday weekend, Western digits, Arabic first with French and English enabled. The year
//! 2026/2027 has three terms; the programmes are full-time, Arabic and Qur'an; six rooms; a winter and
//! a spring break named for the season (research R3). The status stays `provisioning`: jobs skip the
//! template and nobody can enter it.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{
    Exception, Ids, Programme, Rows, SCHOOL, SPRING_BREAK, TERM_1, TERM_2, TERM_3, Term, WINTER_BREAK, YEAR_END,
    YEAR_START, ts,
};
use crate::Result;

pub const NAME_AR: &str = "مدرسة النور النموذجية";
pub const NAME_LATIN: &str = "École Nour (démo)";
pub const SLUG: &str = "demo-template";
pub const PALETTE: &str = "sidr";

pub fn build(r: &mut Rows, ids: &mut Ids) {
    r.campus = ids.id();
    r.year = ids.id();
    r.terms = vec![
        Term { id: ids.id(), label: "الفصل الأول", range: TERM_1 },
        Term { id: ids.id(), label: "الفصل الثاني", range: TERM_2 },
        Term { id: ids.id(), label: "الفصل الثالث", range: TERM_3 },
    ];
    // Teaching days: the full-time programme follows the school (Sunday to Thursday); the two
    // afternoon programmes choose their own; Arabic also teaches on Saturday, a weekly rest day, so
    // the week tables show a weekend session (013 FR-009).
    r.programmes = vec![
        Programme { id: ids.id(), name: "الأقسام الكاملة", days: None },
        Programme { id: ids.id(), name: "العربية", days: Some(vec![7, 2, 4, 6]) },
        Programme { id: ids.id(), name: "حلقة القرآن", days: Some(vec![1, 3]) },
    ];
    r.rooms = vec![
        (ids.id(), "غرفة 1"),
        (ids.id(), "غرفة 2"),
        (ids.id(), "غرفة 3"),
        (ids.id(), "غرفة 4"),
        (ids.id(), "غرفة 5"),
        (ids.id(), "المكتبة"),
    ];
    r.exceptions = vec![
        Exception { id: ids.id(), kind: "holiday", label: "عطلة الشتاء", range: WINTER_BREAK, published: true },
        Exception { id: ids.id(), kind: "holiday", label: "عطلة الربيع", range: SPRING_BREAK, published: true },
        // A draft the office has not published yet: a day of closure for works.
        Exception {
            id: ids.id(),
            kind: "closure",
            label: "إغلاق للصيانة",
            range: (super::day(2027, 1, 14), super::day(2027, 1, 15)),
            published: false,
        },
    ];
}

pub async fn write_school(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    tx.execute(
        "INSERT INTO public.schools (id, slug, name_ar, name_latin, status, timezone, currency, currency_minor_units, \
             weekend_days, digit_system, month_names, calendar_display, default_language, enabled_languages, \
             attendance_mode, phone_region, palette_id, typeface, contact_phone, contact_address) \
         VALUES ($1, $2, $3, $4, 'provisioning', 'Africa/Algiers', 'DZD', 2, ARRAY[5, 6]::smallint[], 'latn', 'maghreb', \
             'gregorian', 'ar', ARRAY['ar', 'fr', 'en'], 'daily', 'DZ', $5, 'readex_pro', '+213 21 00 00 01', \
             '12، شارع السنابل، حيّ الروضة، الجزائر')",
        &[&SCHOOL, &SLUG, &NAME_AR, &NAME_LATIN, &PALETTE],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.campuses (id, school_id, name) VALUES ($1, $2, 'المقر الرئيسي')",
        &[&r.campus, &SCHOOL],
    )
    .await?;
    Ok(())
}

pub async fn write_calendar(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    tx.execute(
        "INSERT INTO public.academic_years (id, school_id, label, starts_on, ends_on, created_by) VALUES ($1, $2, '2026/2027', $3, $4, $5)",
        &[&r.year, &SCHOOL, &YEAR_START, &YEAR_END, &r.director],
    )
    .await?;
    for t in &r.terms {
        tx.execute(
            "INSERT INTO public.terms (id, school_id, academic_year_id, label, starts_on, ends_on) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&t.id, &SCHOOL, &r.year, &t.label, &t.range.0, &t.range.1],
        )
        .await?;
    }
    // The year before, so a report can be stepped back through its terms and years (029 FR-001).
    let past = tx
        .query_one(
            "INSERT INTO public.academic_years (id, school_id, label, starts_on, ends_on, created_by) \
             SELECT md5(id::text || 'past')::uuid, school_id, '2025/2026', (starts_on - interval '1 year')::date, \
                    (ends_on - interval '1 year')::date, created_by FROM public.academic_years WHERE id = $1 RETURNING id",
            &[&r.year],
        )
        .await?
        .get::<_, uuid::Uuid>(0);
    tx.execute(
        "INSERT INTO public.terms (id, school_id, academic_year_id, label, starts_on, ends_on) \
         SELECT md5(id::text || 'past')::uuid, school_id, $2, label, (starts_on - interval '1 year')::date, \
                (ends_on - interval '1 year')::date FROM public.terms WHERE academic_year_id = $1",
        &[&r.year, &past],
    )
    .await?;
    for p in &r.programmes {
        tx.execute(
            "INSERT INTO public.programmes (id, school_id, name, teaching_days) VALUES ($1, $2, $3, $4)",
            &[&p.id, &SCHOOL, &p.name, &p.days],
        )
        .await?;
    }
    for (id, name) in &r.rooms {
        tx.execute(
            "INSERT INTO public.rooms (id, school_id, campus_id, name) VALUES ($1, $2, $3, $4)",
            &[id, &SCHOOL, &r.campus, name],
        )
        .await?;
    }
    Ok(())
}

/// The two publications the calendar and the timetable need, and the exceptions that point at the
/// first. Called by `timetable::write`, which owns the order of publication, timetable and sessions.
pub async fn write_exceptions(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let published_at = ts(super::day(2026, 8, 30), "09:00:00");
    tx.execute(
        "INSERT INTO public.timetable_publications (id, school_id, kind, published_by, published_at, affected_from, affected_to, \
             summary, materialised_until, materialised_at) \
         VALUES ($1, $2, 'changes', $3, $4::text::timestamptz, $5, $6, '{}'::jsonb, $6, $4::text::timestamptz)",
        &[&r.changes_publication, &SCHOOL, &r.director, &published_at, &WINTER_BREAK.0, &SPRING_BREAK.1],
    )
    .await?;
    for e in &r.exceptions {
        let publication: Option<Uuid> = e.published.then_some(r.changes_publication);
        let status = if e.published { "published" } else { "draft" };
        tx.execute(
            "INSERT INTO public.calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, status, publication_id, created_by) \
             VALUES ($1, $2, $3::text::public.exception_kind, $4, $5, $6, $7::text::public.publishing_status, $8, $9)",
            &[&e.id, &SCHOOL, &e.kind, &e.label, &e.range.0, &e.range.1, &status, &publication, &r.director],
        )
        .await?;
    }
    Ok(())
}
