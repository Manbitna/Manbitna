//! The figures of the office's daily entry (051 FR-015, R6), in one statement so that a page's counts stay within
//! the request budget. Each shares its predicate with the list it leads to.

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::types::Type;

use crate::Result;
use crate::context::Request;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Today {
    pub late_registers: i64,
    pub uncovered: i64,
    pub absent_to_call: i64,
}

/// The office's figures of `today` (the school's date) at `now`.
pub async fn today(req: &Request<'_>, today: NaiveDate, now: DateTime<Utc>) -> Result<Today> {
    let sql = format!(
        "WITH {outstanding},
        {uncovered}
        SELECT (SELECT count(*) FROM outstanding),
               (SELECT count(*) FROM uncovered),
               (SELECT count(*) FROM student_attendance_effective e
                 WHERE e.school_id = (SELECT app.current_school_id()) AND e.register_date = $1
                   AND e.effective_mark IN ('absent', 'late', 'excused')
                   AND NOT EXISTS (SELECT 1 FROM family_contact_attempts f WHERE {attempt}))",
        outstanding = crate::homes::outstanding_cte(),
        uncovered = crate::homes::UNCOVERED_CTE,
        attempt = crate::contact::ATTEMPT_ON_MARK,
    );
    let rows = req.tx.query_typed(&sql, &[(&today, Type::DATE), (&now, Type::TIMESTAMPTZ)]).await?;
    let r = &rows[0];
    Ok(Today { late_registers: r.try_get(0)?, uncovered: r.try_get(1)?, absent_to_call: r.try_get(2)? })
}
