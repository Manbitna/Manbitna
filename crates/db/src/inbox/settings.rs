use domain::Permission;
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::inbox::{Refusal, access::PUBLISH_SCOPE, commands::reserve};

#[derive(Clone, Debug)]
pub struct Settings {
    pub office_primary: Option<Uuid>,
    pub office_backup: Option<Uuid>,
    pub urgent_primary: Option<Uuid>,
    pub urgent_backup: Option<Uuid>,
    pub student_question_ages: Vec<(i32, i32)>,
    pub sender_corrections: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            office_primary: None,
            office_backup: None,
            urgent_primary: None,
            urgent_backup: None,
            student_question_ages: Vec::new(),
            sender_corrections: true,
        }
    }
}

impl Settings {
    fn duties(&self) -> [Option<Uuid>; 4] {
        [
            self.office_primary,
            self.office_backup,
            self.urgent_primary,
            self.urgent_backup,
        ]
    }
}

fn authorised(req: &Request<'_>) -> Result<(), Refusal> {
    (req.actor.role.is_office() && req.actor.has_permission(Permission::ManageRoles))
        .then_some(())
        .ok_or(Refusal::Forbidden)
}

pub async fn get_settings(req: &Request<'_>) -> Result<Settings, Refusal> {
    authorised(req)?;
    let rows = req.tx.query_typed(
        "SELECT office_primary_id, office_backup_id, urgent_primary_id, urgent_backup_id, sender_corrections,
                ARRAY(SELECT lower(age) FROM unnest(student_question_ages) AS age),
                ARRAY(SELECT upper(age) - 1 FROM unnest(student_question_ages) AS age)
         FROM inbox_settings WHERE school_id = app.current_school_id()",
        &[],
    ).await?;
    Ok(rows.first().map_or_else(Settings::default, |row| {
        let minimum: Vec<i32> = row.get(5);
        let maximum: Vec<i32> = row.get(6);
        Settings {
            office_primary: row.get(0),
            office_backup: row.get(1),
            urgent_primary: row.get(2),
            urgent_backup: row.get(3),
            sender_corrections: row.get(4),
            student_question_ages: minimum.into_iter().zip(maximum).collect(),
        }
    }))
}

/// Whether sorted age bands can be kept: each runs upwards and none overlaps the next.
pub fn ages_fit(ages: &[(i32, i32)]) -> bool {
    ages.iter().all(|&(first, last)| 0 <= first && first <= last && last < i32::MAX) && ages.windows(2).all(|pair| pair[0].1 < pair[1].0)
}

pub async fn set_settings(
    req: &Request<'_>,
    settings: &Settings,
    key: Uuid,
) -> Result<Settings, Refusal> {
    authorised(req)?;
    let mut settings = settings.clone();
    settings.student_question_ages.sort_unstable();
    let ages = &settings.student_question_ages;
    if !ages_fit(ages)
        || settings
            .office_primary
            .is_some_and(|id| settings.office_backup == Some(id))
        || settings
            .urgent_primary
            .is_some_and(|id| settings.urgent_backup == Some(id))
    {
        return Err(Refusal::Invalid);
    }

    let duties = settings.duties();
    let written = reserve(
        req,
        "inbox.settings",
        key,
        &json!([duties, ages, settings.sender_corrections]),
        Some(req.actor.school_id),
        1,
    )
    .await?;
    if written.replay {
        return Ok(settings);
    }
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended(app.current_school_id()::text, 6180))",
            &[],
        )
        .await?;
    let old = get_settings(req).await?;
    let ranges: Vec<_> = ages
        .iter()
        .map(|(first, last)| format!("[{first},{last}]"))
        .collect();
    let sql = format!("{PUBLISH_SCOPE}
        INSERT INTO inbox_settings (id, school_id, office_primary_id, office_backup_id, urgent_primary_id,
                                    urgent_backup_id, student_question_ages, sender_corrections)
        SELECT app.uuid_v7(), ctx.school_id, $1, $2, $3, $4,
               ARRAY(SELECT entry::int4range FROM unnest($5::text[]) entry), $6
        FROM context ctx WHERE NOT EXISTS (
            SELECT FROM unnest(ARRAY[$1::uuid, $2, $3, $4]) target(id)
            WHERE target.id IS NOT NULL AND NOT EXISTS (
                SELECT FROM memberships m WHERE m.school_id = ctx.school_id AND m.id = target.id
                  AND m.role IN ('director', 'administrator') AND m.status = 'active'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day))
        ON CONFLICT (school_id) DO UPDATE SET
          office_primary_id = excluded.office_primary_id, office_backup_id = excluded.office_backup_id,
          urgent_primary_id = excluded.urgent_primary_id, urgent_backup_id = excluded.urgent_backup_id,
          student_question_ages = excluded.student_question_ages, sender_corrections = excluded.sender_corrections
        RETURNING id");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&settings.office_primary, Type::UUID),
                (&settings.office_backup, Type::UUID),
                (&settings.urgent_primary, Type::UUID),
                (&settings.urgent_backup, Type::UUID),
                (&ranges, Type::TEXT_ARRAY),
                (&settings.sender_corrections, Type::BOOL),
            ],
        )
        .await?;
    let id: Uuid = rows.first().ok_or(Refusal::Invalid)?.get(0);
    let note = AuditEvent::new("inbox.settings_updated", "inbox_settings", id)
        .change("duties", json!(old.duties()), json!(duties))
        .change(
            "student_question_ages",
            json!(old.student_question_ages),
            json!(ages),
        )
        .change(
            "sender_corrections",
            json!(old.sender_corrections),
            json!(settings.sender_corrections),
        );
    audit(&req.tx, req, req.request_id, &note).await?;
    Ok(settings)
}

/// Only the currently entered student persona can use its own permission: an adult learner always, anyone
/// else inside the school's age bands (FR-017).
pub async fn student_question_scope(
    req: &Request<'_>,
) -> Result<Option<super::OptionRow>, Refusal> {
    if req.actor.role != domain::Role::Student {
        return Ok(None);
    }
    let sql = format!("{PUBLISH_SCOPE}
        SELECT s.id, coalesce(p.name_ar, p.name_latin)
        FROM context ctx
        LEFT JOIN inbox_settings settings ON settings.school_id = ctx.school_id
        JOIN students s ON s.school_id = ctx.school_id AND s.person_id = ctx.person_id AND s.status = 'enrolled'
        JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
        WHERE ctx.actor_role = 'student' AND (s.adult_learner OR (s.date_of_birth <= ctx.school_day
          AND EXISTS (SELECT FROM unnest(settings.student_question_ages) AS band
                      WHERE band @> extract(year FROM age(ctx.school_day, s.date_of_birth))::int)))");
    let rows = req.tx.query_typed(&sql, &[]).await?;
    Ok(rows.first().map(|r| super::OptionRow {
        id: r.get(0),
        label: r.get(1),
    }))
}
