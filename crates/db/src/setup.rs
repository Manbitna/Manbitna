//! What a school has recorded of its setup (008 FR-011): one statement of `EXISTS`, nothing stored. Row
//! level security limits every table to the request's school. The school's details and weekend are in its
//! own row, which the request already holds.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::Result;

/// Which kinds of record exist.
#[derive(Clone, Copy, Debug, Default)]
pub struct Recorded {
    pub year: bool,
    pub programme: bool,
    pub room: bool,
    /// Someone who teaches and whose stint has not ended.
    pub teacher: bool,
    pub group: bool,
    pub student: bool,
    /// A timetable was published, whatever replaced it since.
    pub timetable: bool,
    /// Read only as far as the viewer may see fee schedules.
    pub fee_schedule: bool,
}

pub async fn recorded(tx: &impl GenericClient, today: chrono::NaiveDate) -> Result<Recorded> {
    let rows = tx
        .query_typed(
            "SELECT EXISTS (SELECT FROM academic_years), \
                    EXISTS (SELECT FROM programmes WHERE enabled), \
                    EXISTS (SELECT FROM rooms WHERE archived_at IS NULL), \
                    EXISTS (SELECT FROM staff WHERE teaching AND (ends_on IS NULL OR ends_on > $1)), \
                    EXISTS (SELECT FROM groups WHERE archived_at IS NULL), \
                    EXISTS (SELECT FROM students), \
                    EXISTS (SELECT FROM timetables WHERE status IN ('published', 'superseded')), \
                    EXISTS (SELECT FROM fee_schedules WHERE archived_at IS NULL)",
            &[(&today, Type::DATE)],
        )
        .await?;
    let r = &rows[0];
    Ok(Recorded {
        year: r.try_get(0)?,
        programme: r.try_get(1)?,
        room: r.try_get(2)?,
        teacher: r.try_get(3)?,
        group: r.try_get(4)?,
        student: r.try_get(5)?,
        timetable: r.try_get(6)?,
        fee_schedule: r.try_get(7)?,
    })
}
