//! What Spotlight (feature 044) shows beside a pupil or a lesson: their class, who pays for them, the
//! programme of a lesson's group and, for the cover coordinator, the names on the absence form. The
//! pupils and lessons are those a permission-checked read already returned; nothing here widens access.

use std::collections::HashMap;

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// The current groups of each pupil, `(group id, label)`.
pub async fn classes(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<HashMap<Uuid, Vec<(Uuid, String)>>> {
    let mut out: HashMap<Uuid, Vec<(Uuid, String)>> = HashMap::new();
    if students.is_empty() {
        return Ok(out);
    }
    let rows = tx
        .query_typed(
            "SELECT e.student_id, g.id, g.label FROM group_enrolments e \
               JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id AND g.archived_at IS NULL \
              WHERE e.school_id = (SELECT app.current_school_id()) AND e.student_id = ANY($1) \
                AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on) \
              ORDER BY g.label",
            &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in rows {
        out.entry(r.get(0)).or_default().push((r.get(1), r.get(2)));
    }
    Ok(out)
}

/// The guardians marked as payer of each pupil on `on`, `(guardian id, name)` in link priority order.
/// A name the reader may not see is empty; the payer is still listed, so one payer is never taken
/// for the only one (FR-016).
pub async fn payers(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<HashMap<Uuid, Vec<(Uuid, String)>>> {
    let mut out: HashMap<Uuid, Vec<(Uuid, String)>> = HashMap::new();
    if students.is_empty() {
        return Ok(out);
    }
    let rows = tx
        .query_typed(
            "SELECT l.student_id, l.guardian_id, coalesce(min(coalesce(nullif(btrim(p.name_ar), ''), p.name_latin)), '') \
               FROM guardian_links l \
               LEFT JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
               LEFT JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = ANY($1) AND l.is_payer \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
              GROUP BY l.student_id, l.guardian_id ORDER BY min(l.priority), l.guardian_id",
            &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in rows {
        out.entry(r.get(0)).or_default().push((r.get(1), r.get(2)));
    }
    Ok(out)
}

/// The programme of each group, the subject a lesson row shows (FR-014).
pub async fn programmes(tx: &impl GenericClient, groups: &[Uuid]) -> Result<HashMap<Uuid, String>> {
    if groups.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = tx
        .query_typed(
            "SELECT g.id, p.name FROM groups g JOIN programmes p ON p.school_id = g.school_id AND p.id = g.programme_id \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = ANY($1)",
            &[(&groups, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// The staff the cover coordinator may name on the absence form, `(staff id, name)`: the same list
/// that form offers. Only called once the cover desk is allowed.
pub async fn absence_staff(tx: &impl GenericClient) -> Result<Vec<(Uuid, String)>> {
    let rows = tx
        .query_typed(
            "SELECT st.id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, '') \
               FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE st.school_id = (SELECT app.current_school_id()) \
              ORDER BY 2, st.id LIMIT 200",
            &[],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// The register each lesson of `on` is taken in (FR-014), from `app.expected_registers`: a lesson
/// with its own register maps to itself; in daily mode every lesson of a group maps to the session
/// that keeps the group's day register. A lesson with no register expected is absent.
pub async fn registers(tx: &impl GenericClient, sessions: &[Uuid], on: NaiveDate) -> Result<HashMap<Uuid, Uuid>> {
    if sessions.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = tx
        .query_typed(
            "SELECT s.id, e.session_id FROM sessions s \
               JOIN app.expected_registers($2, $2 + 1) e ON e.group_id = s.group_id AND e.register_date = s.session_date \
                AND (e.session_id = s.id OR e.scope = 'day') \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY($1)",
            &[(&sessions, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}
