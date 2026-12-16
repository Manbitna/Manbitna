//! The audience of a publication, for feature 005's "timetable changed" notices (feature 003 US4 T080;
//! research R9). 003 sends nothing itself.
//!
//! A publication row holds ids and counts, never person lists. This resolves the ids into who should
//! hear of it, at the moment 005 asks: the persons of the teachers it names, the students on the rosters
//! of its groups over its dates, and the guardians with a link to those students over the same dates
//! (half-open). Every read is the caller's school only (row-level security).

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// Who a publication concerns, as ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Audience {
    /// The persons of the teachers whose slots changed.
    pub teacher_person_ids: Vec<Uuid>,
    /// The students on the affected groups' rosters (002 status `enrolled`).
    pub student_ids: Vec<Uuid>,
    /// The guardians linked to those students (`guardians.id`).
    pub guardian_ids: Vec<Uuid>,
}

/// The audience of a publication, or `None` when there is no such publication in this school.
pub async fn publication_audience(
    tx: &impl GenericClient,
    publication_id: Uuid,
) -> Result<Option<Audience>> {
    let rows = tx
        .query_typed(
            "SELECT affected_group_ids, affected_staff_ids, affected_from, affected_to FROM timetable_publications WHERE id = $1",
            &[(&publication_id, Type::UUID)],
        )
        .await?;
    let Some(p) = rows.first() else {
        return Ok(None);
    };
    let groups: Vec<Uuid> = p.try_get(0)?;
    let staff: Vec<Uuid> = p.try_get(1)?;
    let (from, to): (chrono::NaiveDate, chrono::NaiveDate) = (p.try_get(2)?, p.try_get(3)?);

    let teachers = tx
        .query_typed(
            "SELECT DISTINCT person_id FROM staff WHERE id = ANY ($1) ORDER BY person_id",
            &[(&staff, Type::UUID_ARRAY)],
        )
        .await?;
    let students = tx
        .query_typed(
            "SELECT DISTINCT e.student_id FROM group_enrolments e \
               JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
              WHERE e.group_id = ANY ($1) AND daterange(e.starts_on, e.ends_on) && daterange($2::date, $3::date) \
              ORDER BY e.student_id",
            &[(&groups, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    let student_ids: Vec<Uuid> = students
        .iter()
        .map(|r| r.try_get(0))
        .collect::<std::result::Result<_, _>>()?;
    let guardians = tx
        .query_typed(
            "SELECT DISTINCT gl.guardian_id FROM guardian_links gl \
              WHERE gl.student_id = ANY ($1) AND daterange(gl.starts_on, gl.ends_on) && daterange($2::date, $3::date) \
              ORDER BY gl.guardian_id",
            &[(&student_ids, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    Ok(Some(Audience {
        teacher_person_ids: teachers
            .iter()
            .map(|r| r.try_get(0))
            .collect::<std::result::Result<_, _>>()?,
        student_ids,
        guardian_ids: guardians
            .iter()
            .map(|r| r.try_get(0))
            .collect::<std::result::Result<_, _>>()?,
    }))
}
