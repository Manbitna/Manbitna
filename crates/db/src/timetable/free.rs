//! Teachers who are free at a time, for feature 004's cover desk (feature 003 US4 T080; openapi
//! `GET /staff/free`).
//!
//! A staff member is offered when they are active on the date (`starts_on <= date < ends_on`), their
//! declared weekly availability contains the time (or they declared none), and they have no session
//! that overlaps it as teacher of record. "Teacher of record" is read through
//! `app.session_teacher_of_record`, so when feature 004 replaces the view to prefer the cover
//! substitute, a teacher who is covering another session at that time is no longer offered, with no
//! change here. Sessions that are cancelled or withdrawn do not occupy anyone. Feature 004 adds its own
//! absence checks on top. No phone number and no pay field is read.

use chrono::{Datelike, NaiveDate, NaiveTime};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::name_of;
use crate::staff::directory::TEACHING;
use crate::Result;

/// A free teacher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeTeacher {
    pub staff_id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    /// `regular`, `occasional` or `external`.
    pub kind: String,
    pub title: Option<String>,
    /// A teacher (018 FR-002); the other employees come after them (FR-026).
    pub teaching: bool,
}

/// The staff free on `on` from `start` to `end`: teachers first, each by name.
pub async fn free_teachers(tx: &impl GenericClient, on: NaiveDate, start: NaiveTime, end: NaiveTime) -> Result<Vec<FreeTeacher>> {
    let weekday = on.weekday().number_from_monday() as i16;
    let rows = tx
        .query_typed(
            &format!("SELECT st.id, st.person_id, pn.name_ar, pn.name_latin, st.kind::text, st.title, tt.teaching \
               FROM staff st \
               JOIN persons pn ON pn.school_id = st.school_id AND pn.id = st.person_id \
              CROSS JOIN LATERAL (SELECT ({TEACHING}) AS teaching FROM staff s WHERE s.school_id = st.school_id AND s.id = st.id) tt \
              WHERE st.starts_on <= $1 AND (st.ends_on IS NULL OR $1 < st.ends_on) \
                AND (NOT EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = st.id AND av.removed_at IS NULL) \
                     OR EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = st.id AND av.removed_at IS NULL \
                                  AND av.weekday = $4 AND av.start_time <= $2 AND $3 <= av.end_time)) \
                AND NOT EXISTS (SELECT 1 FROM sessions se \
                                  JOIN app.session_teacher_of_record tor ON tor.school_id = se.school_id AND tor.session_id = se.id \
                                 WHERE tor.staff_id = st.id AND se.session_date = $1 \
                                   AND se.status IN ('scheduled', 'changed', 'taught') \
                                   AND se.start_time < $3 AND $2 < se.end_time) \
              ORDER BY tt.teaching DESC, pn.name_search, st.id"),
            &[(&on, Type::DATE), (&start, Type::TIME), (&end, Type::TIME), (&weekday, Type::INT2)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(FreeTeacher {
                staff_id: r.try_get(0)?,
                person_id: r.try_get(1)?,
                name: name_of(r.try_get(2)?, r.try_get(3)?),
                kind: r.try_get(4)?,
                title: r.try_get(5)?,
                teaching: r.try_get(6)?,
            })
        })
        .collect()
}
