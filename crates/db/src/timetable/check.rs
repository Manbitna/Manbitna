//! The check of a draft: what blocks it and what only warns (feature 003 US4 T078; FR-012; research
//! R3, R9, R12).
//!
//! **Blocking** items are the ones the database or the repository would refuse a slot for, rechecked
//! over the whole draft: a group, a room or a teacher booked twice (the exclusion constraints make this
//! impossible in a draft, so it is a safety net), a teacher whose stint does not cover the version's
//! first day (`teacher_inactive`) and a teacher with no assignment to the group in the version's dates
//! (`teacher_not_assigned`; a clone can carry one that has ended since). **Warnings** never block:
//! a teacher outside the availability they declared, students who are in two groups that meet at the
//! same time (counted), a slot with no teacher or no room, a teacher whose employment ends inside the
//! period, a group whose term ends inside it and a slot on a day that has since become a weekend.
//!
//! The "period" of a version is its dates, and for a regular version, which has no end, its first eight
//! weeks (`PERIOD_DAYS`), so a term that ends next month is flagged and one that ends next year is not.
//! Rosters are read on the later of the version's first day and today.

use chrono::NaiveDate;
use domain::timetable::{Blocking, BlockingCode, Warning, WarningCode, clash_resources};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::slots::{self, SlotRow};
use super::{name_of};
use crate::Result;

/// How far a regular version, which has no end, is looked at for ends of terms and stints (days).
pub const PERIOD_DAYS: i32 = 56;

/// The check of a version.
#[derive(Clone, Debug, Default)]
pub struct Check {
    pub blocking: Vec<Blocking>,
    pub warnings: Vec<Warning>,
}

/// The blocking items and the warnings of a version, or `None` when there is no such version.
pub async fn check(tx: &impl GenericClient, timetable_id: Uuid, today: NaiveDate) -> Result<Option<Check>> {
    let found = tx.query_typed("SELECT effective_from FROM timetables WHERE id = $1", &[(&timetable_id, Type::UUID)]).await?;
    let Some(row) = found.first() else {
        return Ok(None);
    };
    let slot_rows = slots::list(tx, timetable_id, row.try_get::<_, NaiveDate>(0)?.max(today)).await?;
    let blocking = blocking(tx, timetable_id, &slot_rows).await?;
    let warnings = warnings(tx, timetable_id, None, today).await?;
    Ok(Some(Check { blocking, warnings }))
}

/// The blocking items of the draft's slots.
pub async fn blocking(tx: &impl GenericClient, timetable_id: Uuid, slot_rows: &[SlotRow]) -> Result<Vec<Blocking>> {
    let mut out = Vec::new();
    // A booking twice, recomputed from the slots.
    for (i, a) in slot_rows.iter().enumerate() {
        for b in &slot_rows[i + 1..] {
            for resource in clash_resources(&a.data(), &b.data()) {
                let (resource_id, resource_name) = match resource {
                    domain::timetable::ClashResource::Group => (Some(b.group_id), b.group_label.clone()),
                    domain::timetable::ClashResource::Room => (b.room_id, b.room_name.clone().unwrap_or_default()),
                    domain::timetable::ClashResource::Teacher => (b.teacher_id, b.teacher_name.clone().unwrap_or_default()),
                };
                out.push(Blocking {
                    code: BlockingCode::SlotClash,
                    slot_id: a.id,
                    clash: Some(domain::timetable::Clash {
                        resource,
                        resource_id,
                        resource_name,
                        slot_id: Some(b.id),
                        session_id: None,
                        group_label: b.group_label.clone(),
                        weekday: b.weekday,
                        date: None,
                        start: b.start_time,
                        end: b.end_time,
                    }),
                    group_label: a.group_label.clone(),
                    teacher_name: a.teacher_name.clone(),
                    weekday: a.weekday,
                    start: a.start_time,
                    end: a.end_time,
                });
            }
        }
    }
    let rows = tx
        .query_typed(
            "SELECT sl.id, g.label, pn.name_ar, pn.name_latin, sl.weekday, sl.start_time, sl.end_time, \
                    NOT (st.starts_on <= t.effective_from AND (st.ends_on IS NULL OR t.effective_from < st.ends_on)) AS inactive, \
                    NOT EXISTS (SELECT 1 FROM teaching_assignments a WHERE a.group_id = sl.group_id AND a.staff_id = sl.teacher_id \
                                  AND daterange(a.starts_on, a.ends_on) && daterange(t.effective_from, t.effective_to)) AS not_assigned \
               FROM timetable_slots sl \
               JOIN timetables t ON t.school_id = sl.school_id AND t.id = sl.timetable_id \
               JOIN groups g ON g.school_id = sl.school_id AND g.id = sl.group_id \
               JOIN staff st ON st.school_id = sl.school_id AND st.id = sl.teacher_id \
               JOIN persons pn ON pn.school_id = st.school_id AND pn.id = st.person_id \
              WHERE sl.timetable_id = $1 AND sl.removed_at IS NULL \
                AND (sl.valid_from IS NULL OR sl.valid_from <= t.effective_from) \
                AND (sl.valid_to IS NULL OR t.effective_from < sl.valid_to) \
              ORDER BY sl.weekday, sl.start_time, sl.id",
            &[(&timetable_id, Type::UUID)],
        )
        .await?;
    for r in &rows {
        let (inactive, not_assigned): (bool, bool) = (r.try_get(7)?, r.try_get(8)?);
        for (flag, code) in [(inactive, BlockingCode::TeacherInactive), (not_assigned && !inactive, BlockingCode::TeacherNotAssigned)] {
            if flag {
                out.push(Blocking {
                    code,
                    slot_id: r.try_get(0)?,
                    clash: None,
                    group_label: r.try_get(1)?,
                    teacher_name: Some(name_of(r.try_get(2)?, r.try_get(3)?)),
                    weekday: r.try_get(4)?,
                    start: r.try_get(5)?,
                    end: r.try_get(6)?,
                });
            }
        }
    }
    Ok(out)
}

/// The warnings of a version, or only those that concern `only` (a slot just saved: its own flags and
/// the overlaps it is part of). Warnings of one code are one entry with every slot they concern; a
/// student overlap is one entry per pair of slots, with the number of students in both groups.
pub async fn warnings(tx: &impl GenericClient, timetable_id: Uuid, only: Option<Uuid>, today: NaiveDate) -> Result<Vec<Warning>> {
    let flags = tx
        .query_typed(
            "SELECT sl.id, sl.teacher_id IS NULL, sl.room_id IS NULL, \
                    (sl.teacher_id IS NOT NULL \
                       AND EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = sl.teacher_id AND av.removed_at IS NULL) \
                       AND NOT EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = sl.teacher_id AND av.removed_at IS NULL \
                                         AND av.weekday = sl.weekday AND av.start_time <= sl.start_time AND sl.end_time <= av.end_time)), \
                    coalesce(st.ends_on > t.effective_from AND st.ends_on < coalesce(t.effective_to, t.effective_from + $3::int), false), \
                    (gr.active_until > t.effective_from AND gr.active_until < coalesce(t.effective_to, t.effective_from + $3::int)), \
                    NOT (sl.weekday = ANY (coalesce(p.teaching_days, ARRAY(SELECT d::smallint FROM generate_series(1, 7) AS d WHERE NOT d = ANY (s.weekend_days))))) \
               FROM timetable_slots sl \
               JOIN timetables t ON t.school_id = sl.school_id AND t.id = sl.timetable_id \
               JOIN schools s ON s.id = t.school_id \
               JOIN groups gr ON gr.school_id = sl.school_id AND gr.id = sl.group_id \
               JOIN programmes p ON p.school_id = gr.school_id AND p.id = gr.programme_id \
               LEFT JOIN staff st ON st.school_id = sl.school_id AND st.id = sl.teacher_id \
              WHERE sl.timetable_id = $1 AND sl.removed_at IS NULL AND ($2::uuid IS NULL OR sl.id = $2) \
                AND (sl.valid_from IS NULL OR sl.valid_from <= greatest(t.effective_from, $4::date)) \
                AND (sl.valid_to IS NULL OR greatest(t.effective_from, $4::date) < sl.valid_to) \
              ORDER BY sl.weekday, sl.start_time, sl.id",
            &[(&timetable_id, Type::UUID), (&only, Type::UUID), (&PERIOD_DAYS, Type::INT4), (&today, Type::DATE)],
        )
        .await?;
    let codes = [
        (1usize, WarningCode::NoTeacher),
        (2, WarningCode::NoRoom),
        (3, WarningCode::TeacherOutsideAvailability),
        (4, WarningCode::TeacherEndsDuring),
        (5, WarningCode::GroupTermEnds),
        (6, WarningCode::OutsideTeachingDays),
    ];
    let mut out: Vec<Warning> = Vec::new();
    for (idx, code) in codes {
        let mut ids = Vec::new();
        for r in &flags {
            if r.try_get::<_, bool>(idx)? {
                ids.push(r.try_get::<_, Uuid>(0)?);
            }
        }
        if !ids.is_empty() {
            out.push(Warning { code, slot_ids: ids, student_count: None });
        }
    }
    let overlaps = tx
        .query_typed(
            "WITH sl AS (SELECT x.id, x.group_id, x.weekday, x.start_time, x.end_time FROM timetable_slots x JOIN timetables t ON t.id = x.timetable_id \
                          WHERE x.timetable_id = $1 AND x.removed_at IS NULL \
                            AND (x.valid_from IS NULL OR x.valid_from <= greatest(t.effective_from, $3::date)) \
                            AND (x.valid_to IS NULL OR greatest(t.effective_from, $3::date) < x.valid_to)), \
                  ref AS (SELECT greatest(t.effective_from, $3::date) AS d FROM timetables t WHERE t.id = $1) \
             SELECT a.id, b.id, count(DISTINCT ea.student_id) \
               FROM sl a \
               JOIN sl b ON b.weekday = a.weekday AND a.id < b.id AND a.group_id <> b.group_id \
                        AND a.start_time < b.end_time AND b.start_time < a.end_time \
               CROSS JOIN ref \
               JOIN group_enrolments ea ON ea.group_id = a.group_id AND ea.starts_on <= ref.d AND (ea.ends_on IS NULL OR ref.d < ea.ends_on) \
               JOIN group_enrolments eb ON eb.group_id = b.group_id AND eb.student_id = ea.student_id \
                                       AND eb.starts_on <= ref.d AND (eb.ends_on IS NULL OR ref.d < eb.ends_on) \
               JOIN students s ON s.school_id = ea.school_id AND s.id = ea.student_id AND s.status = 'enrolled' \
              WHERE ($2::uuid IS NULL OR a.id = $2 OR b.id = $2) \
              GROUP BY a.id, b.id, a.weekday, a.start_time \
              ORDER BY a.weekday, a.start_time, a.id, b.id",
            &[(&timetable_id, Type::UUID), (&only, Type::UUID), (&today, Type::DATE)],
        )
        .await?;
    for r in &overlaps {
        out.push(Warning { code: WarningCode::StudentOverlap, slot_ids: vec![r.try_get(0)?, r.try_get(1)?], student_count: Some(r.try_get(2)?) });
    }
    out.sort_by_key(|w| w.code);
    Ok(out)
}
