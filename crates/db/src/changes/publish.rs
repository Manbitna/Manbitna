//! Preview and publish of chosen drafts on their own (feature 003 US5 T099, T102; FR-013, FR-014, FR-016;
//! research R5, R7, R9, R16).
//!
//! [`publish`] takes any mix of drafted session changes and drafted calendar exceptions and applies them
//! **in one transaction** as one publication of kind `changes`:
//!
//! 1. the session changes, in the order they were drafted, each validated again ([`super::drafts::check`]):
//!    a room, time or teacher change writes the value, pins the field in `overridden` and marks the session
//!    `changed`, keeping the previous value in `applied_before`; a cancel goes through
//!    `db::sessions::cancel`, a restore through `db::sessions::reinstate`, an add inserts a `one_off`
//!    session;
//! 2. the exceptions become `published`, and `reconcile_window` cancels the sessions they cover (first 14
//!    days at once, the rest returned for the queue);
//! 3. the publication row (ids and counts, never person lists), and one audit event per change and per
//!    exception, each with its reason;
//! 4. the deferred session constraints are checked (`SET CONSTRAINTS ALL IMMEDIATE`), so a booking that
//!    clashes refuses the whole call and nothing is half applied (the caller drops the request).
//!
//! [`preview`] is the same function inside a savepoint that is rolled back: the office sees exactly what the
//! publish does, and the counts are the ones the publish writes.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use domain::ports::RegisterMarksPort;
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::drafts::{self, ChangeRow};
use super::{Kind, actions, split_windows};
use crate::audit::{AuditEvent, audit};
use crate::calendar::CalendarException;
use crate::context::Request;
use crate::sessions::{self, CancelReason};
use crate::timetable::preview::{Named, audience_counts};
use crate::timetable::publish::{PublicationRow, get_publication};
use crate::timetable::reconcile::{self, Counts};
use crate::timetable::{Outcome, Refusal, constraint_of, name_of};
use crate::{Error, Result};

/// The drafts to publish together.
#[derive(Clone, Debug, Default)]
pub struct ChangeSet {
    pub session_changes: Vec<Uuid>,
    pub exceptions: Vec<Uuid>,
}

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self.session_changes.is_empty() && self.exceptions.is_empty()
    }
}

/// What a publish did, or a preview would do.
#[derive(Clone, Debug)]
pub struct Applied {
    pub publication: PublicationRow,
    pub changes: Vec<ChangeRow>,
    pub exceptions: Vec<CalendarException>,
    pub groups: Vec<Named>,
    pub teachers: Vec<Named>,
    pub students: i64,
    pub guardians: i64,
    pub sessions: Counts,
    pub affected_from: NaiveDate,
    /// Exclusive.
    pub affected_to: NaiveDate,
    /// The windows left for the queue after the first 14 days.
    pub windows: Vec<(NaiveDate, NaiveDate)>,
}

/// Names for ids: groups and staff, in id order.
async fn named_groups(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Vec<Named>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx.query_typed("SELECT id, label FROM groups WHERE id = ANY ($1) ORDER BY label, id", &[(&ids, Type::UUID_ARRAY)]).await?;
    rows.iter().map(|r| Ok(Named { id: r.try_get(0)?, name: r.try_get(1)? })).collect()
}

async fn named_staff(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Vec<Named>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx
        .query_typed(
            "SELECT st.id, p.name_ar, p.name_latin FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = ANY ($1) ORDER BY p.name_ar, st.id",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(|r| Ok(Named { id: r.try_get(0)?, name: name_of(r.try_get(1)?, r.try_get(2)?) })).collect()
}

/// Settles the three deferred booking constraints of the sessions now (a clash refuses the call), and defers them
/// again, so the other deferred keys of the transaction (the ones that point at the publication row) keep their
/// own timing.
pub(crate) async fn settle(req: &Request<'_>) -> Outcome<()> {
    const BOOKINGS: &str = "sessions_group_excl, sessions_room_excl, sessions_teacher_excl";
    req.tx.batch_execute(&format!("SET CONSTRAINTS {BOOKINGS} IMMEDIATE")).await.map_err(|e| match constraint_of(&e) {
        Some(("23P01", c)) if c.starts_with("sessions_") => Refusal::SlotClash(Vec::new()),
        _ => Refusal::Db(Error::Postgres(e)),
    })?;
    req.tx.batch_execute(&format!("SET CONSTRAINTS {BOOKINGS} DEFERRED")).await?;
    Ok(())
}

/// Writes the publication row of kind `changes`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn write_publication(
    req: &Request<'_>,
    publication_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    groups: &[Named],
    teachers: &[Named],
    students: i64,
    guardians: i64,
    counts: Counts,
    materialised_until: NaiveDate,
) -> Result<()> {
    let summary = json!({
        "teachers": teachers.len(),
        "groups": groups.len(),
        "students": students,
        "guardians": guardians,
        "sessions": { "created": counts.created, "updated": counts.updated, "withdrawn": counts.withdrawn, "cancelled": counts.cancelled },
    });
    let group_ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect::<BTreeSet<_>>().into_iter().collect();
    let staff_ids: Vec<Uuid> = teachers.iter().map(|g| g.id).collect::<BTreeSet<_>>().into_iter().collect();
    let by = req.actor.membership_id;
    req.tx
        .execute_typed(
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to, \
                                                 affected_group_ids, affected_staff_ids, summary, materialised_until, materialised_at) \
             VALUES ($1, (SELECT app.current_school_id()), 'changes', $2, $3, $4, $5, $6, $7, $8, CASE WHEN $8::date >= $4::date THEN now() END)",
            &[
                (&publication_id, Type::UUID),
                (&by, Type::UUID),
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&group_ids, Type::UUID_ARRAY),
                (&staff_ids, Type::UUID_ARRAY),
                (&summary, Type::JSONB),
                (&materialised_until, Type::DATE),
            ],
        )
        .await?;
    Ok(())
}

/// The groups and teachers of the sessions in `[from, to)` of a programme (all when `None`): who an
/// exception concerns, read after the sessions were reconciled.
pub(crate) async fn concerned_by_range(
    tx: &impl GenericClient,
    from: NaiveDate,
    to: NaiveDate,
    programme: Option<Uuid>,
) -> Result<(BTreeSet<Uuid>, BTreeSet<Uuid>)> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT s.group_id, s.teacher_id FROM sessions s JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE s.session_date >= $1 AND s.session_date < $2 AND ($3::uuid IS NULL OR g.programme_id = $3)",
            &[(&from, Type::DATE), (&to, Type::DATE), (&programme, Type::UUID)],
        )
        .await?;
    let mut groups = BTreeSet::new();
    let mut teachers = BTreeSet::new();
    for r in &rows {
        groups.insert(r.try_get::<_, Uuid>(0)?);
        if let Some(t) = r.try_get::<_, Option<Uuid>>(1)? {
            teachers.insert(t);
        }
    }
    Ok((groups, teachers))
}

async fn apply(req: &Request<'_>, marks: &impl RegisterMarksPort, publication_id: Uuid, today: NaiveDate, set: &ChangeSet) -> Outcome<Applied> {
    if set.is_empty() {
        return Err(Refusal::Invalid("session_change_ids", "changes-error-empty"));
    }
    let tx = &req.tx;
    let mut counts = Counts::default();
    let mut groups: BTreeSet<Uuid> = BTreeSet::new();
    let mut teachers: BTreeSet<Uuid> = BTreeSet::new();
    let mut dates: Vec<NaiveDate> = Vec::new();

    // 1. The session changes, in the order they were drafted.
    let mut changes = Vec::new();
    {
        let mut wanted: Vec<Uuid> = set.session_changes.clone();
        wanted.sort();
        wanted.dedup();
        let mut rows = Vec::new();
        for id in &wanted {
            let locked = tx.query_typed("SELECT status::text FROM session_changes WHERE id = $1 FOR UPDATE", &[(id, Type::UUID)]).await?;
            let status: String = locked.first().ok_or(Refusal::NotFound)?.try_get(0)?;
            if status != "draft" {
                return Err(Refusal::NotADraft);
            }
            rows.push(drafts::get(tx, *id).await?.ok_or(Refusal::NotFound)?);
        }
        rows.sort_by_key(|c| (c.created_at, c.id));
        for change in rows {
            drafts::check(tx, marks, change.kind, change.session_id, &change.after).await?;
            let before = apply_one(req, marks, &change, &mut counts).await?;
            let recorded = record(req, &change).await?;
            if let Some(g) = change.group_id {
                groups.insert(g);
            }
            if let Some(d) = change.date {
                dates.push(d);
            }
            // The teacher before and after a change of teacher, the teacher of the session otherwise.
            if let Some(t) = change.after_uuid("teacher_id") {
                teachers.insert(t);
            }
            if let Some(s) = change.session_id
                && let Some(row) = tx.query_typed("SELECT teacher_id FROM sessions WHERE id = $1", &[(&s, Type::UUID)]).await?.first()
                && let Some(t) = row.try_get::<_, Option<Uuid>>(0)?
            {
                teachers.insert(t);
            }
            if let Some(Value::Object(old)) = &before
                && let Some(t) = old.get("teacher_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok())
            {
                teachers.insert(t);
            }
            tx.execute_typed(
                "UPDATE session_changes SET status = 'published', publication_id = $2, applied_before = $3, change_id = $4 WHERE id = $1",
                &[(&change.id, Type::UUID), (&publication_id, Type::UUID), (&before, Type::JSONB), (&recorded, Type::UUID)],
            )
            .await?;
            let mut event = AuditEvent::new(actions::CHANGE_PUBLISHED, "session_change", change.id)
                .change("kind", json!(null), json!(change.kind.as_str()))
                .change("after", json!(null), change.after.clone())
                .change("publication_id", json!(null), json!(publication_id.to_string()));
            if let Some(s) = change.session_id {
                event = event.change("session_id", json!(null), json!(s.to_string()));
            }
            if let Some(b) = &before {
                event = event.change("applied_before", json!(null), b.clone());
            }
            // 039: the reason of a change to an extra session is optional (empty when not given).
            if !change.reason.trim().is_empty() {
                event = event.reason(&change.reason);
            }
            audit(tx, req, req.request_id, &event).await?;
            changes.push(change);
        }
    }

    // 2. The exceptions, then the sessions they cover.
    let mut exceptions = Vec::new();
    let mut ex_from: Option<NaiveDate> = None;
    let mut ex_to: Option<NaiveDate> = None;
    let mut ex_programmes: Vec<Option<Uuid>> = Vec::new();
    {
        let mut wanted: Vec<Uuid> = set.exceptions.clone();
        wanted.sort();
        wanted.dedup();
        for id in &wanted {
            tx.query_typed("SELECT 1 FROM calendar_exceptions WHERE id = $1 FOR UPDATE", &[(id, Type::UUID)]).await?;
            let e = crate::calendar::exceptions::get(tx, *id).await?.ok_or(Refusal::NotFound)?;
            if e.status != "draft" {
                return Err(Refusal::NotADraft);
            }
            if e.ends_on <= today {
                return Err(Refusal::EffectiveDateInPast);
            }
            tx.execute_typed(
                "UPDATE calendar_exceptions SET status = 'published', publication_id = $2, updated_at = now() WHERE id = $1 AND status = 'draft'",
                &[(id, Type::UUID), (&publication_id, Type::UUID)],
            )
            .await?;
            let from = e.starts_on.max(today);
            ex_from = Some(ex_from.map_or(from, |f| f.min(from)));
            ex_to = Some(ex_to.map_or(e.ends_on, |t| t.max(e.ends_on)));
            ex_programmes.push(e.programme_id);
            let event = AuditEvent::new(actions::EXCEPTION_PUBLISHED, "calendar_exception", e.id)
                .reason(&e.label)
                .change("status", json!("draft"), json!("published"))
                .change("kind", json!(null), json!(e.kind))
                .change("starts_on", json!(null), json!(e.starts_on.to_string()))
                .change("ends_on", json!(null), json!(e.ends_on.to_string()))
                .change("programme_id", json!(null), json!(e.programme_id.map(|p| p.to_string())))
                .change("publication_id", json!(null), json!(publication_id.to_string()));
            audit(tx, req, req.request_id, &event).await?;
            exceptions.push(crate::calendar::exceptions::get(tx, *id).await?.ok_or(Refusal::NotFound)?);
        }
    }
    let mut windows = Vec::new();
    let mut first_until: Option<NaiveDate> = None;
    if let (Some(from), Some(to)) = (ex_from, ex_to)
        && let Some(((a, b), rest)) = split_windows(from, to)
    {
        counts += reconcile::reconcile_window(tx, a, b).await?;
        first_until = Some(b);
        windows = rest;
        dates.push(from);
        dates.push(to.pred_opt().unwrap_or(to));
    }

    // 4. Who is concerned, and the publication.
    if let (Some(from), Some(to)) = (ex_from, ex_to) {
        for programme in ex_programmes.iter().copied().collect::<BTreeSet<_>>() {
            let (g, t) = concerned_by_range(tx, from, to, programme).await?;
            groups.extend(g);
            teachers.extend(t);
        }
    }
    let affected_from = dates.iter().copied().min().unwrap_or(today);
    let affected_to = dates.iter().copied().max().map_or(today.succ_opt().unwrap_or(today), |d| d.succ_opt().unwrap_or(d));
    let group_ids: Vec<Uuid> = groups.into_iter().collect();
    let staff_ids: Vec<Uuid> = teachers.into_iter().collect();
    let group_names = named_groups(tx, &group_ids).await?;
    let teacher_names = named_staff(tx, &staff_ids).await?;
    let (students, guardians) = audience_counts(tx, &group_ids, affected_from, affected_to).await?;
    // The queue's windows cover the exception range; the publication is done when they are.
    let until = first_until.map_or(affected_to, |u| if windows.is_empty() { affected_to.max(u) } else { u });
    write_publication(req, publication_id, affected_from, affected_to, &group_names, &teacher_names, students, guardians, counts, until).await?;
    // A booking that clashes refuses the whole call (after the publication row, which the deferred keys point at).
    settle(req).await?;
    let publication = get_publication(tx, publication_id).await?.ok_or(Refusal::NotFound)?;
    Ok(Applied {
        publication,
        changes,
        exceptions,
        groups: group_names,
        teachers: teacher_names,
        students,
        guardians,
        sessions: counts,
        affected_from,
        affected_to,
        windows,
    })
}

/// The record of a change that published apps still send through a draft (064 research R5). A restore takes a
/// cancellation back and is not a change of its own.
async fn record(req: &Request<'_>, change: &ChangeRow) -> Outcome<Option<Uuid>> {
    use crate::timetable_changes::{Action, Record, Scope};
    let action = match change.kind {
        Kind::Room => Action::Room,
        Kind::Time => Action::Move,
        Kind::Teacher => Action::Teacher,
        Kind::Cancel => Action::Cancel,
        Kind::Add => Action::Add,
        Kind::Restore => return Ok(None),
    };
    let ids = req.tx.query_typed("SELECT app.uuid_v7(), app.uuid_v7()", &[]).await?;
    // shortcut: the draft does not say which surface sent it; carry it here when the list must show it.
    let mut record = Record::new(ids[0].try_get(0)?, ids[0].try_get(1)?, action, Scope::Once, change.date.unwrap_or(req.actor.school.today), "web");
    record.at_once = true;
    record.write(req).await?;
    Ok(Some(record.id))
}

/// Applies one session change and returns what it overwrote (`applied_before`).
async fn apply_one(req: &Request<'_>, marks: &impl RegisterMarksPort, change: &ChangeRow, counts: &mut Counts) -> Outcome<Option<Value>> {
    let tx = &req.tx;
    match change.kind {
        Kind::Room | Kind::Time | Kind::Teacher => {
            let id = change.session_id.ok_or(Refusal::NotFound)?;
            let before = sessions::state(tx, id, true).await?.ok_or(Refusal::NotFound)?;
            let pin = change.kind.pins().unwrap_or_default();
            let (sql, previous) = match change.kind {
                Kind::Room => (
                    "UPDATE sessions SET room_id = $2, overridden = CASE WHEN 'room' = ANY (overridden) THEN overridden ELSE array_append(overridden, 'room'::override_field) END, \
                            status = 'changed', updated_at = now() WHERE id = $1",
                    json!({ "room_id": before.room_id.map(|r| r.to_string()) }),
                ),
                Kind::Teacher => (
                    "UPDATE sessions SET teacher_id = $2, overridden = CASE WHEN 'teacher' = ANY (overridden) THEN overridden ELSE array_append(overridden, 'teacher'::override_field) END, \
                            status = 'changed', updated_at = now() WHERE id = $1",
                    json!({ "teacher_id": before.teacher_id.map(|r| r.to_string()) }),
                ),
                _ => (
                    "UPDATE sessions SET start_time = $2, end_time = $3, overridden = CASE WHEN 'time' = ANY (overridden) THEN overridden ELSE array_append(overridden, 'time'::override_field) END, \
                            status = 'changed', updated_at = now() WHERE id = $1",
                    json!({ "start_time": domain::timetable::format_time(before.start_time), "end_time": domain::timetable::format_time(before.end_time) }),
                ),
            };
            debug_assert!(!pin.is_empty());
            match change.kind {
                Kind::Room => {
                    let room = change.after_uuid("room_id");
                    tx.execute_typed(sql, &[(&id, Type::UUID), (&room, Type::UUID)]).await?;
                }
                Kind::Teacher => {
                    let teacher = change.after_uuid("teacher_id");
                    tx.execute_typed(sql, &[(&id, Type::UUID), (&teacher, Type::UUID)]).await?;
                }
                _ => {
                    let (Some(s), Some(e)) = (change.after_time("start_time"), change.after_time("end_time")) else {
                        return Err(Refusal::Invalid("start_time", "validation-required"));
                    };
                    tx.execute_typed(sql, &[(&id, Type::UUID), (&s, Type::TIME), (&e, Type::TIME)]).await?;
                    // 039 R3: a time change of an extra session may move its date too.
                    if let Some(d) = change.after.get("session_date").and_then(Value::as_str).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
                        tx.execute_typed("UPDATE sessions SET session_date = $2 WHERE id = $1", &[(&id, Type::UUID), (&d, Type::DATE)]).await?;
                    }
                }
            }
            counts.updated += 1;
            Ok(Some(previous))
        }
        Kind::Cancel => {
            let id = change.session_id.ok_or(Refusal::NotFound)?;
            sessions::cancel(req, marks, id, CancelReason::Office, Some(&change.reason)).await?;
            counts.cancelled += 1;
            Ok(Some(json!({ "status": "scheduled" })))
        }
        Kind::Restore => {
            let id = change.session_id.ok_or(Refusal::NotFound)?;
            sessions::reinstate(req, id, CancelReason::Office).await?;
            counts.updated += 1;
            Ok(Some(json!({ "status": "cancelled", "cancel_reason": "office" })))
        }
        Kind::Add => {
            let group = change.after_uuid("group_id").ok_or(Refusal::Invalid("group_id", "validation-required"))?;
            let date = change.date.ok_or(Refusal::Invalid("session_date", "validation-required"))?;
            let (Some(s), Some(e)) = (change.after_time("start_time"), change.after_time("end_time")) else {
                return Err(Refusal::Invalid("start_time", "validation-required"));
            };
            let teacher = change.after_uuid("teacher_id");
            let room = change.after_uuid("room_id");
            let inserted = tx
                .query_typed(
                    "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source, status) \
                     VALUES (app.uuid_v7(), (SELECT app.current_school_id()), $1, $2, $3, $4, $5, $6, 'one_off', 'scheduled') RETURNING id",
                    &[(&group, Type::UUID), (&date, Type::DATE), (&s, Type::TIME), (&e, Type::TIME), (&teacher, Type::UUID), (&room, Type::UUID)],
                )
                .await?;
            counts.created += 1;
            // 039: an `add` that carries `extra` is an extra session.
            crate::extra_sessions::add::on_publish(req, inserted[0].try_get(0)?, change).await?;
            Ok(None)
        }
    }
}

/// What publishing the chosen drafts would do, with every change undone: nothing is written and the
/// request's transaction is left as it was.
pub async fn preview(req: &Request<'_>, marks: &impl RegisterMarksPort, today: NaiveDate, set: &ChangeSet) -> Outcome<Applied> {
    req.tx.batch_execute("SAVEPOINT changes_preview").await?;
    let result = apply(req, marks, Uuid::nil(), today, set).await;
    let undone = req.tx.batch_execute("ROLLBACK TO SAVEPOINT changes_preview").await;
    let applied = result?;
    undone?;
    Ok(applied)
}

/// Publishes the chosen drafts as one publication. The caller commits and then sends `windows` to the
/// queue; a refusal means the caller drops the request and nothing is kept.
pub async fn publish(req: &Request<'_>, marks: &impl RegisterMarksPort, publication_id: Uuid, today: NaiveDate, set: &ChangeSet) -> Outcome<Applied> {
    apply(req, marks, publication_id, today, set).await
}
