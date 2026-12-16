//! Publishing and withdrawing a timetable version (feature 003 US4 T079, T087; FR-013, FR-014, FR-016;
//! research R2, R4, R9, R16).
//!
//! [`publish`] runs the same plan as the preview (`preview::plan`: the draft's lock, the supersession
//! of the regular version it replaces, the counts through `app.desired_sessions`), then writes: it
//! reconciles the **first 14 days** at once, so tomorrow is right when the office sees the
//! confirmation, writes the publication row (ids and counts, never person lists) and the audit event,
//! and returns the further 14-day windows up to the end of the affected terms. The caller commits and
//! then sends them to the queue (`app::jobs`); a lost message is repaired by the daily catch-up.
//!
//! The effective date is never before today, a stale preview is `timetable_stale`, blocking items are
//! `publication_blocked`, and one-off changes that would be dropped need `confirm_withdrawn_one_offs`.
//! The deferred session constraints are checked before the function returns (`SET CONSTRAINTS ALL
//! IMMEDIATE`), so a clash a published version would cause is refused here and nothing is half applied.
//!
//! [`withdraw`] takes back a published version that has not started: the version becomes `withdrawn`
//! with its reason, a regular version's predecessor is reopened (open-ended again), and the sessions
//! are reconciled the same way, with a publication row of their own so the progress is visible. The
//! past is never touched: only sessions that have not started and are not locked change (research R7).

use chrono::{DateTime, NaiveDate, Utc};
use domain::timetable::{Kind, affected_to, first_window, windows};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::preview::{Named, Plan, PublishInput, audience_counts, changes_of, ids_of, plan};
use super::reconcile::{self, Counts};
use super::slots;
use super::versions::{self, TimetableRow};
use super::{Outcome, Refusal, actions, constraint_of, name_of};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::{Error, Result};

/// A publication, as the history and the progress banner show it.
#[derive(Clone, Debug)]
pub struct PublicationRow {
    pub id: Uuid,
    /// `timetable` or `changes`.
    pub kind: String,
    pub timetable_id: Option<Uuid>,
    pub timetable_label: Option<String>,
    pub published_by_name: String,
    pub published_at: DateTime<Utc>,
    pub affected_from: NaiveDate,
    /// Exclusive.
    pub affected_to: NaiveDate,
    pub affected_group_ids: Vec<Uuid>,
    pub affected_staff_ids: Vec<Uuid>,
    /// `{teachers, groups, students, guardians, sessions: {created, updated, withdrawn, cancelled}}`.
    pub summary: Value,
    /// Every date before this has been reconciled.
    pub materialised_until: Option<NaiveDate>,
    pub materialised_at: Option<DateTime<Utc>>,
}

impl PublicationRow {
    /// Whether generation has finished.
    pub fn done(&self) -> bool {
        self.materialised_at.is_some()
    }

    /// A counter of the summary (`teachers`, `groups`, `students`, `guardians`).
    pub fn count(&self, key: &str) -> i64 {
        self.summary.get(key).and_then(Value::as_i64).unwrap_or(0)
    }

    /// A counter of the summary's `sessions` object (`created`, `updated`, `withdrawn`, `cancelled`).
    pub fn sessions(&self, key: &str) -> i64 {
        self.summary
            .get("sessions")
            .and_then(|s| s.get(key))
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }
}

const PUBLICATION_SELECT: &str = "SELECT p.id, p.kind::text, p.timetable_id, t.label, pn.name_ar, pn.name_latin, p.published_at, p.affected_from, p.affected_to, \
            p.affected_group_ids, p.affected_staff_ids, p.summary, p.materialised_until, p.materialised_at \
       FROM timetable_publications p \
       LEFT JOIN timetables t ON t.school_id = p.school_id AND t.id = p.timetable_id \
       LEFT JOIN memberships m ON m.school_id = p.school_id AND m.id = p.published_by \
       LEFT JOIN persons pn ON pn.school_id = m.school_id AND pn.id = m.person_id";

fn publication_of(r: &tokio_postgres::Row) -> Result<PublicationRow> {
    Ok(PublicationRow {
        id: r.try_get(0)?,
        kind: r.try_get(1)?,
        timetable_id: r.try_get(2)?,
        timetable_label: r.try_get(3)?,
        published_by_name: name_of(r.try_get(4)?, r.try_get(5)?),
        published_at: r.try_get(6)?,
        affected_from: r.try_get(7)?,
        affected_to: r.try_get(8)?,
        affected_group_ids: r.try_get(9)?,
        affected_staff_ids: r.try_get(10)?,
        summary: r.try_get(11)?,
        materialised_until: r.try_get(12)?,
        materialised_at: r.try_get(13)?,
    })
}

/// One publication.
pub async fn get_publication(tx: &impl GenericClient, id: Uuid) -> Result<Option<PublicationRow>> {
    let rows = tx
        .query_typed(
            &format!("{PUBLICATION_SELECT} WHERE p.id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(publication_of).transpose()
}

/// The publications, newest first, `limit` of them from `offset`.
pub async fn list_publications(
    tx: &impl GenericClient,
    limit: i64,
    offset: i64,
) -> Result<Vec<PublicationRow>> {
    let rows = tx
        .query_typed(
            &format!("{PUBLICATION_SELECT} ORDER BY p.published_at DESC, p.id LIMIT $1 OFFSET $2"),
            &[(&limit, Type::INT8), (&offset, Type::INT8)],
        )
        .await?;
    rows.iter().map(publication_of).collect()
}

/// A publication whose generation has not finished, for the progress banner's polling.
pub async fn pending_count(tx: &impl GenericClient) -> Result<i64> {
    let rows = tx
        .query_typed("SELECT count(*) FROM timetable_publications WHERE kind = 'timetable' AND materialised_at IS NULL", &[])
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Records that the dates before `until` are reconciled; the publication is done once `until` reaches
/// the end of its range. Windows may finish out of order after a retry, so the progress only moves
/// forward and a retried earlier window never moves it back; the daily catch-up repairs a window whose
/// message was lost. Returns whether the publication is done.
pub async fn record_progress(
    tx: &impl GenericClient,
    publication_id: Uuid,
    until: NaiveDate,
) -> Result<bool> {
    let rows = tx
        .query_typed(
            "UPDATE timetable_publications \
                SET materialised_until = greatest(coalesce(materialised_until, $2::date), $2::date), \
                    materialised_at = CASE WHEN greatest(coalesce(materialised_until, $2::date), $2::date) >= affected_to \
                                           THEN coalesce(materialised_at, now()) ELSE materialised_at END \
              WHERE id = $1 \
              RETURNING materialised_at IS NOT NULL",
            &[(&publication_id, Type::UUID), (&until, Type::DATE)],
        )
        .await?;
    match rows.first() {
        Some(r) => Ok(r.try_get(0)?),
        None => Ok(true),
    }
}

/// A publication or withdrawal that has been applied in the transaction: the row, what the first
/// window did, and the windows left for the queue (each at most 14 days).
#[derive(Clone, Debug)]
pub struct Published {
    pub publication: PublicationRow,
    pub timetable: TimetableRow,
    pub first_window: Counts,
    pub windows: Vec<(NaiveDate, NaiveDate)>,
    pub plan: Plan,
}

#[allow(clippy::too_many_arguments)]
async fn write_publication(
    req: &Request<'_>,
    publication_id: Uuid,
    timetable_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    teachers: &[Named],
    groups: &[Named],
    students: i64,
    guardians: i64,
    sessions: Counts,
) -> Result<(Counts, Vec<(NaiveDate, NaiveDate)>)> {
    // The first 14 days now; the rest is the queue's.
    let Some(((first_from, first_to), _)) = first_window(from, to) else {
        return Err(Error::Data("an empty publication range".into()));
    };
    let first = reconcile::reconcile_window(&req.tx, first_from, first_to).await?;
    let rest: Vec<(NaiveDate, NaiveDate)> = if first_to < to {
        windows(first_to, to)
    } else {
        Vec::new()
    };
    let summary = json!({
        "teachers": teachers.len(),
        "groups": groups.len(),
        "students": students,
        "guardians": guardians,
        "sessions": { "created": sessions.created, "updated": sessions.updated, "withdrawn": sessions.withdrawn, "cancelled": sessions.cancelled },
    });
    let group_ids = ids_of(groups);
    let staff_ids = ids_of(teachers);
    let by = req.actor.membership_id;
    req.tx
        .execute_typed(
            "INSERT INTO timetable_publications (id, school_id, kind, timetable_id, published_by, affected_from, affected_to, \
                                                 affected_group_ids, affected_staff_ids, summary, materialised_until, materialised_at) \
             VALUES ($1, (SELECT app.current_school_id()), 'timetable', $2, $3, $4, $5, $6, $7, $8, $9, CASE WHEN $9::date >= $5::date THEN now() END)",
            &[
                (&publication_id, Type::UUID),
                (&timetable_id, Type::UUID),
                (&by, Type::UUID),
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&group_ids, Type::UUID_ARRAY),
                (&staff_ids, Type::UUID_ARRAY),
                (&summary, Type::JSONB),
                (&first_to, Type::DATE),
            ],
        )
        .await?;
    Ok((first, rest))
}

/// The deferred session constraints, checked now so that a booking the new sessions would break is
/// refused here, with nothing half applied.
async fn settle(req: &Request<'_>) -> Outcome<()> {
    req.tx
        .batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
        .await
        .map_err(|e| match constraint_of(&e) {
            Some(("23P01", c)) if c.starts_with("sessions_") => Refusal::SlotClash(Vec::new()),
            _ => Refusal::Db(Error::Postgres(e)),
        })?;
    Ok(())
}

/// Publishes a draft. `publication_id` is the id of the publication row (the caller's UUIDv7).
pub async fn publish(
    req: &Request<'_>,
    id: Uuid,
    publication_id: Uuid,
    today: NaiveDate,
    input: &PublishInput,
) -> Outcome<Published> {
    let plan = plan(req, id, publication_id, today, input).await?;
    if !plan.check.blocking.is_empty() {
        return Err(Refusal::PublicationBlocked(plan.check.blocking.clone()));
    }
    if plan.dry.orphaned_one_offs > 0 && !input.confirm_withdrawn_one_offs {
        return Err(Refusal::OrphanedOneOffs(plan.dry.orphaned_one_offs));
    }
    let (first, rest) = write_publication(
        req,
        publication_id,
        id,
        plan.affected_from,
        plan.affected_to,
        &plan.teachers,
        &plan.groups,
        plan.students,
        plan.guardians,
        plan.dry.counts,
    )
    .await?;
    settle(req).await?;
    let (added, removed, changed) = (
        plan.changes
            .iter()
            .filter(|c| c.kind == domain::timetable::ChangeKind::Added)
            .count(),
        plan.changes
            .iter()
            .filter(|c| c.kind == domain::timetable::ChangeKind::Removed)
            .count(),
        plan.changes
            .iter()
            .filter(|c| c.kind == domain::timetable::ChangeKind::Changed)
            .count(),
    );
    let event = AuditEvent::new(actions::PUBLISHED, "timetable", id)
        .change("status", json!("draft"), json!("published"))
        .change("kind", json!(null), json!(plan.timetable.kind))
        .change("label", json!(null), json!(plan.timetable.label))
        .change(
            "effective_from",
            json!(null),
            json!(plan.timetable.effective_from.to_string()),
        )
        .change(
            "effective_to",
            json!(null),
            json!(plan.timetable.effective_to.map(|d| d.to_string())),
        )
        .change(
            "replaces_id",
            json!(null),
            json!(plan.replaces.as_ref().map(|p| p.id.to_string())),
        )
        .change(
            "slots",
            json!(null),
            json!({ "added": added, "removed": removed, "changed": changed }),
        )
        .change(
            "publication_id",
            json!(null),
            json!(publication_id.to_string()),
        );
    audit(&req.tx, req, req.request_id, &event).await?;
    let publication = get_publication(&req.tx, publication_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let timetable = versions::get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    Ok(Published {
        publication,
        timetable,
        first_window: first,
        windows: rest,
        plan,
    })
}

/// Withdraws a published version that has not started. A regular version's predecessor is reopened.
pub async fn withdraw(
    req: &Request<'_>,
    id: Uuid,
    publication_id: Uuid,
    today: NaiveDate,
    reason: &str,
) -> Outcome<Published> {
    let tx = &req.tx;
    let locked = tx
        .query_typed(
            &format!("{} WHERE t.id = $1 FOR UPDATE OF t", versions::SELECT),
            &[(&id, Type::UUID)],
        )
        .await?;
    let timetable = versions::row_of(locked.first().ok_or(Refusal::NotFound)?)?;
    if timetable.status != "published" {
        return Err(Refusal::NotPublished);
    }
    if timetable.effective_from <= today {
        return Err(Refusal::TimetableStarted);
    }
    let kind = Kind::parse(&timetable.kind).ok_or(Refusal::NotFound)?;
    let predecessor = match timetable.replaces_id {
        Some(p) if kind == Kind::Regular => {
            let rows = tx
                .query_typed(
                    &format!("{} WHERE t.id = $1 FOR UPDATE OF t", versions::SELECT),
                    &[(&p, Type::UUID)],
                )
                .await?;
            rows.first()
                .map(versions::row_of)
                .transpose()?
                .filter(|p| p.status == "superseded")
        }
        _ => None,
    };
    let new_slots = slots::list(tx, id).await?;
    let old_slots = match &predecessor {
        Some(p) => slots::list(tx, p.id).await?,
        None => Vec::new(),
    };

    tx.execute_typed(
        "UPDATE timetables SET status = 'withdrawn', closed_reason = $2 WHERE id = $1",
        &[(&id, Type::UUID), (&reason, Type::TEXT)],
    )
    .await?;
    if let Some(p) = &predecessor {
        tx.execute_typed(
            "UPDATE timetables SET status = 'published', effective_to = NULL WHERE id = $1",
            &[(&p.id, Type::UUID)],
        )
        .await?;
    }

    let mut ids = vec![id];
    ids.extend(predecessor.as_ref().map(|p| p.id));
    let furthest = {
        let rows = tx
            .query_typed(
                "SELECT max(g.active_until) FROM timetable_slots sl \
                   JOIN groups g ON g.school_id = sl.school_id AND g.id = sl.group_id \
                  WHERE sl.timetable_id = ANY ($1) AND sl.removed_at IS NULL",
                &[(&ids, Type::UUID_ARRAY)],
            )
            .await?;
        rows[0].try_get::<_, Option<NaiveDate>>(0)?
    };
    let from = timetable.effective_from;
    let to = affected_to(kind, from, timetable.effective_to, furthest);
    // What the withdrawal changes is the difference the other way round.
    let (changes, teachers, groups) = changes_of(&new_slots, &old_slots);
    let group_ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
    let (students, guardians) = audience_counts(tx, &group_ids, from, to).await?;
    let dry = reconcile::dry_run(tx, from, to).await?;

    let (first, rest) = write_publication(
        req,
        publication_id,
        id,
        from,
        to,
        &teachers,
        &groups,
        students,
        guardians,
        dry.counts,
    )
    .await?;
    settle(req).await?;
    let event = AuditEvent::new(actions::WITHDRAWN, "timetable", id)
        .reason(reason)
        .change("status", json!("published"), json!("withdrawn"))
        .change(
            "reopened_id",
            json!(null),
            json!(predecessor.as_ref().map(|p| p.id.to_string())),
        )
        .change(
            "publication_id",
            json!(null),
            json!(publication_id.to_string()),
        );
    audit(&req.tx, req, req.request_id, &event).await?;
    let publication = get_publication(&req.tx, publication_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let after = versions::get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    let plan = Plan {
        timetable: timetable.clone(),
        slots: Vec::new(),
        replaces: predecessor,
        affected_from: from,
        affected_to: to,
        changes,
        teachers,
        groups,
        students,
        guardians,
        dry,
        check: Default::default(),
    };
    Ok(Published {
        publication,
        timetable: after,
        first_window: first,
        windows: rest,
        plan,
    })
}
