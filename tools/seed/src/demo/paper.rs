//! Teachers on paper (061) and photo reading (060 FR-026): one teacher on paper, the printable
//! attendance sheet for their group (layout 1), one past returned attendance sheet linked to a
//! submitted register with `from_photo = true`, and the school's nine end-of-term choices. One sheet
//! stands in each of the sheets page's views (068): waiting, not returned, not printed, entered.

use chrono::Duration;
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::groups::FIRST_A;
use super::{ANCHOR, Ids, Rows, SCHOOL};
use crate::Result;

#[derive(Default)]
pub struct Data {
    /// The ids of the way of working, printable sheet, its printing, photo-read sheet, its events, choices,
    /// the sheet not returned and its printing, the sheet not printed, and the photo sheet's closing.
    ids: [Uuid; 12],
    group: Uuid,
}

impl Data {
    /// Id of the past returned attendance sheet linked to a `from_photo = true` submitted register (060 FR-026).
    pub fn photo_sheet_id(&self) -> Uuid {
        self.ids[3]
    }
}

pub fn build(r: &Rows, ids: &mut Ids) -> Data {
    Data { ids: std::array::from_fn(|_| ids.id()), group: r.groups[FIRST_A].id }
}

pub async fn write(tx: &Transaction<'_>, data: &Data) -> Result<()> {
    let [work, sheet, printed, photo_sheet, photo_printed, photo_returned, photo_entered, choices, late, late_printed, unprinted, photo_finished] = data.ids;
    let last_sunday = ANCHOR - Duration::days(7);
    let last_thursday = ANCHOR - Duration::days(3);
    // A teacher of the class with no sign-in of their own comes first: the personas keep the app.
    tx.execute(
        "WITH taught AS ( \
             SELECT t.id AS staff_id, t.person_id, s.session_date FROM sessions s \
               JOIN staff t ON t.school_id = s.school_id AND t.id = s.teacher_id \
              WHERE s.school_id = $1 AND s.group_id = $2 AND s.session_date >= $6 \
              ORDER BY EXISTS (SELECT 1 FROM memberships m WHERE m.school_id = t.school_id AND m.person_id = t.person_id AND m.account_id IS NOT NULL), \
                       s.session_date, s.id LIMIT 1), \
         director AS (SELECT id FROM memberships WHERE school_id = $1 AND role = 'director' ORDER BY id LIMIT 1), \
         marked AS ( \
             INSERT INTO staff_work_marks (id, school_id, person_id, on_paper, set_by, set_at) \
             SELECT $3, $1, taught.person_id, true, director.id, ($6::date)::timestamptz FROM taught, director), \
         sheet AS ( \
             INSERT INTO paper_sheets (id, school_id, number, kind, layout, staff_id, group_id, starts_on, ends_on, content, created_by) \
             SELECT $4, $1, 1, 'attendance', 1, taught.staff_id, $2, taught.session_date, taught.session_date + 4, \
                    jsonb_build_object( \
                        'students', (SELECT coalesce(jsonb_agg(e.student_id ORDER BY e.student_id), '[]') FROM group_enrolments e \
                                      WHERE e.school_id = $1 AND e.group_id = $2 AND e.ends_on IS NULL), \
                        'sessions', (SELECT coalesce(jsonb_agg(s.id ORDER BY s.session_date, s.start_time), '[]') FROM sessions s \
                                      WHERE s.school_id = $1 AND s.group_id = $2 AND s.teacher_id = taught.staff_id \
                                        AND s.session_date BETWEEN taught.session_date AND taught.session_date + 4)), \
                    director.id \
               FROM taught, director) \
         INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id, at) \
         SELECT $5, $1, $4, 'printed', director.id, $6::date - 1 + time '15:00' FROM director",
        &[&SCHOOL, &data.group, &work, &sheet, &printed, &ANCHOR],
    )
    .await?;
    // 060 FR-026: a second layout-1 attendance sheet for last week, returned and entered from a photo.
    tx.execute(
        "WITH last_taught AS ( \
             SELECT t.id AS staff_id FROM sessions s \
               JOIN staff t ON t.school_id = s.school_id AND t.id = s.teacher_id \
              WHERE s.school_id = $1 AND s.group_id = $2 AND s.session_date = $7::date + 1 \
              ORDER BY s.start_time, s.id LIMIT 1), \
         director AS (SELECT id FROM memberships WHERE school_id = $1 AND role = 'director' ORDER BY id LIMIT 1), \
         photo_sheet AS ( \
             INSERT INTO paper_sheets (id, school_id, number, kind, layout, staff_id, group_id, starts_on, ends_on, content, created_by) \
             SELECT $3, $1, 2, 'attendance', 1, last_taught.staff_id, $2, $7, $8, \
                    jsonb_build_object( \
                        'students', (SELECT coalesce(jsonb_agg(e.student_id ORDER BY e.student_id), '[]') FROM group_enrolments e \
                                      WHERE e.school_id = $1 AND e.group_id = $2 AND e.ends_on IS NULL), \
                        'sessions', (SELECT coalesce(jsonb_agg(s.id ORDER BY s.session_date, s.start_time), '[]') FROM sessions s \
                                      WHERE s.school_id = $1 AND s.group_id = $2 AND s.session_date BETWEEN $7 AND $8)), \
                    director.id \
               FROM last_taught, director), \
         ev_printed AS ( \
             INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id, at) \
             SELECT $4, $1, $3, 'printed', director.id, $7::date - 1 + time '15:00' FROM director), \
         ev_returned AS ( \
             INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, page, actor_membership_id, at) \
             SELECT $5, $1, $3, 'returned', 1, director.id, $8::date + time '13:00' FROM director) \
         INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id, from_photo, at) \
         SELECT $6, $1, $3, 'entered', director.id, true, $8::date + time '14:00' FROM director",
        &[&SCHOOL, &data.group, &photo_sheet, &photo_printed, &photo_returned, &photo_entered, &last_sunday, &last_thursday],
    )
    .await?;
    // 068: nothing more is expected from last week's photo sheet.
    tx.execute(
        "INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id, at) \
         SELECT $3, school_id, id, 'finished', created_by, $4::date + time '15:00' FROM paper_sheets WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &photo_sheet, &photo_finished, &last_thursday],
    )
    .await?;
    // 068: last week's availability sheet was printed and never came back.
    tx.execute(
        "WITH taught AS (SELECT staff_id, created_by FROM paper_sheets WHERE id = $2), \
         sheet AS ( \
             INSERT INTO paper_sheets (id, school_id, number, kind, layout, staff_id, starts_on, ends_on, content, created_by) \
             SELECT $3, $1, 3, 'availability', 1, staff_id, $5, $6, '{}'::jsonb, created_by FROM taught) \
         INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id, at) \
         SELECT $4, $1, $3, 'printed', created_by, $5::date - 1 + time '15:00' FROM taught",
        &[&SCHOOL, &sheet, &late, &late_printed, &last_sunday, &last_thursday],
    )
    .await?;
    // 068: and this week's sheet, made again, still waits for the printer.
    tx.execute(
        "INSERT INTO paper_sheets (id, school_id, number, kind, layout, staff_id, group_id, starts_on, ends_on, content, created_by) \
         SELECT $3, school_id, 4, kind, layout, staff_id, group_id, starts_on, ends_on, content, created_by FROM paper_sheets \
          WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &sheet, &unprinted],
    )
    .await
    .map(drop)?;
    tx.execute(
        "INSERT INTO paper_choices (id, school_id, labels, actor_membership_id) \
         SELECT $2, $1, ARRAY['الاجتهاد', 'المشاركة', 'التحسّن', 'الانتباه', 'المراجعة', 'ترتيب الكراس', \
                              'مراجعة يومية', 'قراءة', 'تكرار الحفظ'], id \
           FROM memberships WHERE school_id = $1 AND role = 'director' ORDER BY id LIMIT 1",
        &[&SCHOOL, &choices],
    )
    .await?;
    Ok(())
}
