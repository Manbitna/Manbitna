//! Teachers on paper (059): one teacher on paper, the attendance sheet printed for their group, and
//! the school's nine end-of-term choices.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::groups::FIRST_A;
use super::{ANCHOR, Ids, Rows, SCHOOL};
use crate::Result;

#[derive(Default)]
pub struct Data {
    /// The ids of the way of working, the sheet, its printing and the choices.
    ids: [Uuid; 4],
    group: Uuid,
}

pub fn build(r: &Rows, ids: &mut Ids) -> Data {
    Data { ids: std::array::from_fn(|_| ids.id()), group: r.groups[FIRST_A].id }
}

pub async fn write(tx: &Transaction<'_>, data: &Data) -> Result<()> {
    let [work, sheet, printed, choices] = data.ids;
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
             INSERT INTO staff_work_marks (id, school_id, person_id, on_paper, set_by) \
             SELECT $3, $1, taught.person_id, true, director.id FROM taught, director), \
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
         INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, actor_membership_id) \
         SELECT $5, $1, $4, 'printed', director.id FROM director",
        &[&SCHOOL, &data.group, &work, &sheet, &printed, &ANCHOR],
    )
    .await?;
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
