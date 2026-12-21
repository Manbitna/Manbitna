use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::Refusal;

pub(super) const PUBLISH_SCOPE: &str = include_str!("access.sql");

#[derive(Clone, Debug)]
pub struct OptionRow {
    pub id: Uuid,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct StaffOption {
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub role: String,
    pub label: String,
}

pub enum AudienceOptions {
    Groups(Vec<OptionRow>),
    Staff(Vec<StaffOption>),
}

pub async fn options(
    req: &Request<'_>,
    staff: bool,
    after: Option<Uuid>,
    limit: i64,
) -> Result<AudienceOptions, Refusal> {
    if staff {
        if !req.actor.role.is_office() {
            return Err(Refusal::Forbidden);
        }
        let sql = format!(
            "{PUBLISH_SCOPE} SELECT id, person_id, role::text, label FROM addressable_staff
               WHERE ($1::uuid IS NULL OR id > $1) ORDER BY id LIMIT $2"
        );
        let rows = req
            .tx
            .query_typed(&sql, &[(&after, Type::UUID), (&limit, Type::INT8)])
            .await?;
        return Ok(AudienceOptions::Staff(
            rows.iter()
                .map(|r| StaffOption {
                    membership_id: r.get(0),
                    person_id: r.get(1),
                    role: r.get(2),
                    label: r.get(3),
                })
                .collect(),
        ));
    }

    let sql = format!(
        "{PUBLISH_SCOPE} SELECT id, label FROM publishable_groups
           WHERE ($1::uuid IS NULL OR id > $1) ORDER BY id LIMIT $2"
    );
    let rows = req
        .tx
        .query_typed(&sql, &[(&after, Type::UUID), (&limit, Type::INT8)])
        .await?;
    Ok(AudienceOptions::Groups(
        rows.iter()
            .map(|r| OptionRow {
                id: r.get(0),
                label: r.get(1),
            })
            .collect(),
    ))
}

/// FR-029: pupils the sender may address by name, labelled with their current class labels.
pub async fn pupil_options(req: &Request<'_>) -> Result<Vec<OptionRow>, Refusal> {
    if !req.actor.role.is_office() && req.actor.role != domain::Role::Teacher {
        return Err(Refusal::Forbidden);
    }
    let sql = format!(
        "{PUBLISH_SCOPE}
        SELECT s.id, concat_ws(' · ', coalesce(p.name_ar, p.name_latin), (
                   SELECT string_agg(g.label, '، ' ORDER BY g.label) FROM context ctx
                   JOIN group_enrolments e ON e.school_id = ctx.school_id AND e.student_id = s.id
                       AND daterange(e.starts_on, e.ends_on) @> ctx.school_day
                   JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id AND g.archived_at IS NULL))
        FROM pupil_reach r JOIN students s ON s.school_id = app.current_school_id() AND s.id = r.id
        JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
        ORDER BY 2, s.id"
    );
    let rows = req.tx.query_typed(&sql, &[]).await?;
    Ok(rows
        .iter()
        .map(|r| OptionRow {
            id: r.get(0),
            label: r.get(1),
        })
        .collect())
}

pub async fn children(req: &Request<'_>) -> Result<Vec<OptionRow>, Refusal> {
    if req.actor.role != domain::Role::Guardian {
        return Ok(vec![]);
    }
    let sql = format!(
        "{PUBLISH_SCOPE}
        SELECT s.id, coalesce(p.name_ar, p.name_latin) AS label
        FROM context ctx
        JOIN guardians ga ON ga.school_id = ctx.school_id AND ga.person_id = ctx.person_id
        JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
        JOIN students s ON s.school_id = ctx.school_id AND s.id = gl.student_id
        JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
        WHERE gl.verified_at IS NOT NULL AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
        ORDER BY s.id"
    );
    let rows = req.tx.query_typed(&sql, &[]).await?;
    Ok(rows
        .iter()
        .map(|r| OptionRow {
            id: r.get(0),
            label: r.get(1),
        })
        .collect())
}

/// Own child choices for starting a private question in the current role.
pub async fn question_children(req: &Request<'_>) -> Result<Vec<OptionRow>, Refusal> {
    if req.actor.role == domain::Role::Student {
        return Ok(super::student_question_scope(req)
            .await?
            .into_iter()
            .collect());
    }
    children(req).await
}

pub struct FamilyOption {
    pub cursor: Uuid,
    pub child: OptionRow,
    pub guardian: OptionRow,
}

pub async fn family_options(
    req: &Request<'_>,
    group: Option<Uuid>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<FamilyOption>, Refusal> {
    if req.actor.role != domain::Role::Teacher {
        return Err(Refusal::Forbidden);
    }
    if let Some(group) = group {
        let today = crate::groups::today(req).await?;
        if !crate::relationships::teacher::reaches_group(&req.tx, req.actor.person_id, group, today)
            .await
        {
            return Err(Refusal::Missing);
        }
    }
    let sql = format!("{PUBLISH_SCOPE}
        SELECT gl.id, s.id, coalesce(child.name_ar, child.name_latin), ga.id, coalesce(p.name_ar, p.name_latin)
        FROM context ctx
        CROSS JOIN LATERAL app.student_ids_in_reach(ctx.membership_id, ctx.school_day) reach(student_id)
        JOIN students s ON s.school_id = ctx.school_id AND s.id = reach.student_id
        JOIN persons child ON child.school_id = s.school_id AND child.id = s.person_id AND child.archived_at IS NULL
        JOIN guardian_links gl ON gl.school_id = s.school_id AND gl.student_id = s.id
        JOIN guardians ga ON ga.school_id = gl.school_id AND ga.id = gl.guardian_id
        JOIN persons p ON p.school_id = ga.school_id AND p.id = ga.person_id AND p.archived_at IS NULL
        WHERE gl.verified_at IS NOT NULL AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
          AND ($1::uuid IS NULL OR EXISTS (SELECT FROM group_enrolments e
              WHERE e.school_id = ctx.school_id AND e.student_id = s.id AND e.group_id = $1
                AND daterange(e.starts_on, e.ends_on) @> ctx.school_day))
          AND ($2::uuid IS NULL OR gl.id > $2)
        ORDER BY gl.id LIMIT $3");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&group, Type::UUID),
                (&after, Type::UUID),
                (&limit, Type::INT8),
            ],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|row| FamilyOption {
            cursor: row.get(0),
            child: OptionRow {
                id: row.get(1),
                label: row.get(2),
            },
            guardian: OptionRow {
                id: row.get(3),
                label: row.get(4),
            },
        })
        .collect())
}
