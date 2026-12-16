//! Feature 024 portrait revisions. Callers must authorise the record before looking it up.

use std::collections::HashMap;

use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::{Result, context::Request};

/// Join the current revision when a statement already loads an authorised subject as `s`.
pub(crate) const STUDENT_MEDIA_JOIN: &str = "LEFT JOIN LATERAL (
    SELECT CASE WHEN present THEN id END AS revision, reason = 'demo_sample' AS sample
    FROM public.profile_photo_revisions
    WHERE school_id = s.school_id AND person_id = s.person_id
    ORDER BY position DESC LIMIT 1
) photo ON true";

pub(crate) fn media_columns(
    row: &tokio_postgres::Row,
    revision: usize,
    sample: usize,
) -> Result<Option<(Uuid, bool)>> {
    let revision: Option<Uuid> = row.try_get(revision)?;
    match revision {
        Some(revision) => Ok(Some((revision, row.try_get(sample)?))),
        None => Ok(None),
    }
}

/// Serialise changes for one school person. The next statement observes the latest committed change.
pub async fn lock(req: &Request<'_>, person: Uuid) -> Result<()> {
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended(
                'profile_photo:' || app.current_school_id()::text || ':' || $1::uuid::text, 0
            ))",
            &[(&person, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// Return the current portrait revision, including the absent state following a removal.
pub async fn current(req: &Request<'_>, person: Uuid) -> Result<Option<Uuid>> {
    Ok(current_media(req, person)
        .await?
        .map(|(revision, _)| revision))
}

pub async fn current_media(req: &Request<'_>, person: Uuid) -> Result<Option<(Uuid, bool)>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT id, present, reason = 'demo_sample'
               FROM profile_photo_revisions
              WHERE school_id = app.current_school_id() AND person_id = $1
              ORDER BY position DESC LIMIT 1",
            &[(&person, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    if row.try_get(1)? {
        Ok(Some((row.try_get(0)?, row.try_get(2)?)))
    } else {
        Ok(None)
    }
}

/// Resolve an already authorised print batch in one statement.
pub async fn current_many(req: &Request<'_>, people: &[Uuid]) -> Result<HashMap<Uuid, Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT person_id, id FROM (
            SELECT DISTINCT ON (person_id) person_id, id, present
            FROM profile_photo_revisions
            WHERE school_id = app.current_school_id() AND person_id = ANY($1)
            ORDER BY person_id, position DESC
         ) latest WHERE present",
            &[(&people, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect()
}

#[derive(Clone, Copy)]
pub enum Change {
    Enrolment,
    StaffCreation,
    Invitation,
    ProfileUpdate,
    ProfileRemove,
}

/// Append under the per-person lock. RLS and the composite references enforce school isolation.
pub async fn append(req: &Request<'_>, person: Uuid, revision: Uuid, change: Change) -> Result<()> {
    let reason = match change {
        Change::Enrolment => "enrolment",
        Change::StaffCreation => "staff_creation",
        Change::Invitation => "invitation",
        Change::ProfileUpdate => "profile_update",
        Change::ProfileRemove => "profile_remove",
    };
    let present = !matches!(change, Change::ProfileRemove);
    req.tx
        .query_typed(
            "INSERT INTO profile_photo_revisions (school_id, person_id, id, present, actor_id, reason)
             VALUES (app.current_school_id(), $1, $2, $3, $4, $5)",
            &[
                (&person, Type::UUID),
                (&revision, Type::UUID),
                (&present, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    Ok(())
}
