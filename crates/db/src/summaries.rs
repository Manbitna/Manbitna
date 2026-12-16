//! The summary numbers above the office lists (012 FR-031, research R9; T040): one statement per
//! list, each over the request's school only (`app.current_school_id()` and row-level security).
//! The caller has already passed the list page's own access check.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::Result;

async fn counts(
    tx: &impl GenericClient,
    sql: &str,
    today: NaiveDate,
    n: usize,
) -> Result<Vec<i64>> {
    let rows = tx.query_typed(sql, &[(&today, Type::DATE)]).await?;
    (0..n).map(|i| Ok(rows[0].try_get(i)?)).collect()
}

/// Students: enrolled, applicants waiting, enrolled students needing follow-up (no guardian, no
/// number, an unverified number or link), as the enrolment queue flags them.
pub async fn students(tx: &impl GenericClient, today: NaiveDate) -> Result<Vec<i64>> {
    let attention = crate::search::ATTENTION;
    let sql = format!(
        "SELECT count(*) FILTER (WHERE s.status = 'enrolled'), \
                count(*) FILTER (WHERE s.status = 'applicant'), \
                count(*) FILTER (WHERE s.status = 'enrolled' AND (a.no_guardian OR a.no_phone OR a.unverified_phone OR a.unverified_link)) \
           FROM students s {attention} \
          WHERE s.school_id = (SELECT app.current_school_id())"
    );
    counts(tx, &sql, today, 3).await
}

/// Staff: active today, of them occasional or external, stints ending within 120 days, starting later.
pub async fn staff(
    tx: &impl GenericClient,
    today: NaiveDate,
    directory: crate::staff::Directory,
) -> Result<Vec<i64>> {
    let teaching = crate::staff::directory::TEACHING;
    let rows = tx.query_typed(
        &format!("SELECT count(*) FILTER (WHERE s.starts_on <= $1 AND (s.ends_on IS NULL OR $1 < s.ends_on)), \
                count(*) FILTER (WHERE s.starts_on <= $1 AND (s.ends_on IS NULL OR $1 < s.ends_on) AND s.kind <> 'regular'), \
                count(*) FILTER (WHERE s.starts_on <= $1 AND s.ends_on > $1 AND s.ends_on <= $1 + 120), \
                count(*) FILTER (WHERE s.starts_on > $1) \
           FROM staff s WHERE s.school_id = (SELECT app.current_school_id()) AND ({teaching}) = $2"),
        &[(&today, Type::DATE), (&directory.teaching(), Type::BOOL)],
    ).await?;
    (0..4).map(|i| Ok(rows[0].try_get(i)?)).collect()
}

/// Groups: open groups, pupils enrolled today, their capacity, groups at or over capacity.
pub async fn groups(tx: &impl GenericClient, today: NaiveDate) -> Result<Vec<i64>> {
    counts(
        tx,
        "WITH g AS ( \
             SELECT g.capacity::bigint AS capacity, \
                    (SELECT count(*) FROM group_enrolments e \
                       JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
                      WHERE e.school_id = g.school_id AND e.group_id = g.id \
                        AND e.starts_on <= $1 AND (e.ends_on IS NULL OR $1 < e.ends_on)) AS n \
               FROM groups g WHERE g.school_id = (SELECT app.current_school_id()) AND g.archived_at IS NULL) \
         SELECT count(*), coalesce(sum(n), 0)::bigint, coalesce(sum(capacity), 0)::bigint, \
                count(*) FILTER (WHERE capacity IS NOT NULL AND n >= capacity) FROM g",
        today,
        4,
    )
    .await
}

/// People: persons on file, persons with an active role, invitations waiting for an answer.
pub async fn people(tx: &impl GenericClient, today: NaiveDate) -> Result<Vec<i64>> {
    counts(
        tx,
        "SELECT (SELECT count(*) FROM persons p WHERE p.school_id = (SELECT app.current_school_id()) AND p.archived_at IS NULL), \
                (SELECT count(DISTINCT m.person_id) FROM memberships m WHERE m.school_id = (SELECT app.current_school_id()) \
                    AND m.status = 'active' AND m.starts_on <= $1 AND (m.ends_on IS NULL OR $1 < m.ends_on)), \
                (SELECT count(*) FROM memberships m WHERE m.school_id = (SELECT app.current_school_id()) AND m.status = 'invited')",
        today,
        3,
    )
    .await
}
