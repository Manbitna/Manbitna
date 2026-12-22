//! What Spotlight (feature 043) shows beside a pupil: their class today and who pays for them. The
//! pupils are those a permission-checked directory already returned; nothing here widens access.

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

/// The guardians marked as payer of each pupil today.
pub async fn payers(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<HashMap<Uuid, Vec<Uuid>>> {
    let mut out: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    if students.is_empty() {
        return Ok(out);
    }
    let rows = tx
        .query_typed(
            "SELECT DISTINCT l.student_id, l.guardian_id FROM guardian_links l \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = ANY($1) AND l.is_payer \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)",
            &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in rows {
        out.entry(r.get(0)).or_default().push(r.get(1));
    }
    Ok(out)
}
