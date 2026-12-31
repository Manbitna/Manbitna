//! The publish preview (feature 003 US4 T078; FR-013; research R9): who is affected if a draft is
//! published, before anyone is.
//!
//! The plan is computed by the **same path as the apply**: [`plan`] takes the draft's lock, supersedes
//! the regular version it replaces, publishes the draft, and counts what `app.desired_sessions` would
//! make of it (`reconcile::dry_run`, the statement `reconcile_window` writes with). [`preview`] runs
//! `plan` inside a savepoint it always rolls back; `publish.rs` runs it for real and goes on to write.
//! A family therefore never sees something the office did not preview.
//!
//! The plan holds ids and counts, never person lists: the slot diff by `slot_key` (added, removed,
//! changed, with before and after), the teachers and groups it concerns, how many students are on
//! those groups' rosters over the affected dates and how many guardians have a link to them (002
//! `guardian_links`, half-open), the session counts to create, update, withdraw and cancel, the
//! one-off changes that stay or would be dropped, and the blocking items and warnings of the check.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use domain::timetable::{ChangeKind, Kind, SlotData, affected_to, diff_slots};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::check::{self, Check};
use super::reconcile::{self, DryRun};
use super::slots::{self, SlotRow};
use super::versions::{self, TimetableRow};
use super::{Outcome, Refusal, constraint_of};
use crate::context::Request;
use crate::{Error, Result};

/// What a publish or a preview is asked to do.
#[derive(Clone, Debug, Default)]
pub struct PublishInput {
    /// The version the caller was told this would replace: `None` means the caller did not say (the
    /// API may omit it); `Some(None)` means "no version" and `Some(Some(id))` that one. A mismatch is
    /// `timetable_stale`.
    pub replaces: Option<Option<Uuid>>,
    /// The office confirmed that one-off changes whose slot no longer exists are dropped.
    pub confirm_withdrawn_one_offs: bool,
}

/// One entry of the slot diff, with the slots as a page shows them.
#[derive(Clone, Debug)]
pub struct SlotChangeRow {
    pub kind: ChangeKind,
    pub slot_key: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub before: Option<SlotRow>,
    pub after: Option<SlotRow>,
}

/// A teacher or a group, as a preview names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub id: Uuid,
    pub name: String,
}

/// The plan of a publication: the preview, and the input of the apply.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The draft, as it was before it was published.
    pub timetable: TimetableRow,
    /// The published regular version this one supersedes, for a regular draft.
    pub replaces: Option<TimetableRow>,
    pub affected_from: NaiveDate,
    /// Exclusive.
    pub affected_to: NaiveDate,
    pub changes: Vec<SlotChangeRow>,
    pub slots: Vec<SlotRow>,
    pub teachers: Vec<Named>,
    pub groups: Vec<Named>,
    pub students: i64,
    pub guardians: i64,
    pub dry: DryRun,
    pub check: Check,
}

fn range_error(e: tokio_postgres::Error) -> Refusal {
    match constraint_of(&e) {
        Some(("23P01", "timetables_published_no_overlap")) => Refusal::TimetableOverlap,
        _ => Refusal::Db(Error::Postgres(e)),
    }
}

/// The exclusive end of the furthest term of the groups that the given versions schedule.
async fn furthest_term(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Option<NaiveDate>> {
    let rows = tx
        .query_typed(
            "SELECT max(g.active_until) FROM timetable_slots sl \
               JOIN groups g ON g.school_id = sl.school_id AND g.id = sl.group_id \
              WHERE sl.timetable_id = ANY ($1) AND sl.removed_at IS NULL",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// The regular version that governs `on`, for a special draft's diff to compare with.
async fn governing_regular(tx: &impl GenericClient, on: NaiveDate) -> Result<Option<TimetableRow>> {
    let rows = tx
        .query_typed(
            &format!(
                "{} WHERE t.kind = 'regular' AND t.status IN ('published', 'superseded') AND t.effective_from <= $1 \
                    AND (t.effective_to IS NULL OR $1 < t.effective_to) ORDER BY t.effective_from DESC LIMIT 1",
                versions::SELECT
            ),
            &[(&on, Type::DATE)],
        )
        .await?;
    rows.first().map(versions::row_of).transpose()
}

/// Students on the rosters of `groups` over `[from, to)` (002 status `enrolled`) and the guardians with
/// a link to them over the same dates (half-open). Counts only.
pub(crate) async fn audience_counts(tx: &impl GenericClient, groups: &[Uuid], from: NaiveDate, to: NaiveDate) -> Result<(i64, i64)> {
    if groups.is_empty() {
        return Ok((0, 0));
    }
    let rows = tx
        .query_typed(
            "WITH stu AS ( \
                SELECT DISTINCT e.student_id FROM group_enrolments e \
                  JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
                 WHERE e.group_id = ANY ($1) AND daterange(e.starts_on, e.ends_on) && daterange($2::date, $3::date)) \
             SELECT (SELECT count(*) FROM stu), \
                    (SELECT count(DISTINCT gl.guardian_id) FROM guardian_links gl \
                      WHERE gl.student_id IN (SELECT student_id FROM stu) \
                        AND daterange(gl.starts_on, gl.ends_on) && daterange($2::date, $3::date))",
            &[(&groups, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    Ok((rows[0].try_get(0)?, rows[0].try_get(1)?))
}

/// What a draft changes, against the version it would replace or, for a limited period, the regular one that
/// governs its first day (064 FR-038, FR-040).
pub async fn draft_changes(tx: &impl GenericClient, draft: &TimetableRow) -> Result<Vec<SlotChangeRow>> {
    let base = match draft.kind.as_str() {
        "regular" => {
            let sql = format!("{} WHERE t.kind = 'regular' AND t.status = 'published' AND t.effective_to IS NULL", versions::SELECT);
            tx.query_typed(&sql, &[]).await?.first().map(versions::row_of).transpose()?
        }
        _ => governing_regular(tx, draft.effective_from).await?,
    };
    let Some(base) = base else { return Ok(Vec::new()) };
    let before = slots::list(tx, base.id, draft.effective_from).await?;
    let after = slots::list(tx, draft.id, draft.effective_from).await?;
    Ok(changes_of(&before, &after).0)
}

/// The slot diff of `new` against `base`, with the teachers and groups it concerns.
pub(crate) fn changes_of(base: &[SlotRow], new: &[SlotRow]) -> (Vec<SlotChangeRow>, Vec<Named>, Vec<Named>) {
    let before: Vec<SlotData> = base.iter().map(SlotRow::data).collect();
    let after: Vec<SlotData> = new.iter().map(SlotRow::data).collect();
    let by_id: BTreeMap<Uuid, &SlotRow> = base.iter().chain(new.iter()).map(|s| (s.id, s)).collect();
    let mut changes = Vec::new();
    let mut teachers: BTreeMap<Uuid, String> = BTreeMap::new();
    let mut groups: BTreeMap<Uuid, String> = BTreeMap::new();
    for d in diff_slots(&before, &after) {
        let b = d.before.as_ref().and_then(|s| by_id.get(&s.id)).map(|s| (*s).clone());
        let a = d.after.as_ref().and_then(|s| by_id.get(&s.id)).map(|s| (*s).clone());
        for s in [&b, &a].into_iter().flatten() {
            groups.insert(s.group_id, s.group_label.clone());
            if let (Some(id), Some(name)) = (s.teacher_id, &s.teacher_name) {
                teachers.insert(id, name.clone());
            }
        }
        let label = a.as_ref().or(b.as_ref()).map(|s| s.group_label.clone()).unwrap_or_default();
        changes.push(SlotChangeRow { kind: d.kind, slot_key: d.slot_key, group_id: d.group_id, group_label: label, before: b, after: a });
    }
    let named = |m: BTreeMap<Uuid, String>| m.into_iter().map(|(id, name)| Named { id, name }).collect::<Vec<_>>();
    (changes, named(teachers), named(groups))
}

/// Takes the draft's lock, publishes it in the caller's transaction (superseding the regular version it
/// replaces) and computes the plan. **It changes rows**: [`preview`] rolls them back, `publish` keeps them.
///
/// The refusals: `not_found`, `not_a_draft`, `effective_date_in_past`, `timetable_overlap` (the version
/// that is current starts on or after this draft, or a published special version covers some of its
/// dates), `timetable_stale` (the caller expected another replaced version).
pub(crate) async fn plan(req: &Request<'_>, id: Uuid, publication_id: Uuid, today: NaiveDate, input: &PublishInput) -> Outcome<Plan> {
    let tx = &req.tx;
    let locked = tx
        .query_typed(&format!("{} WHERE t.id = $1 FOR UPDATE OF t", versions::SELECT), &[(&id, Type::UUID)])
        .await?;
    let timetable = versions::row_of(locked.first().ok_or(Refusal::NotFound)?)?;
    if timetable.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    let kind = Kind::parse(&timetable.kind).ok_or(Refusal::NotFound)?;
    if timetable.effective_from < today {
        return Err(Refusal::EffectiveDateInPast);
    }

    let replaces = if kind == Kind::Regular {
        let rows = tx
            .query_typed(
                &format!(
                    "{} WHERE t.kind = 'regular' AND t.status = 'published' AND t.effective_to IS NULL AND t.id <> $1 FOR UPDATE OF t",
                    versions::SELECT
                ),
                &[(&id, Type::UUID)],
            )
            .await?;
        rows.first().map(versions::row_of).transpose()?
    } else {
        None
    };
    if let Some(p) = &replaces
        && p.effective_from >= timetable.effective_from
    {
        return Err(Refusal::TimetableOverlap);
    }
    if let Some(expected) = input.replaces
        && expected != replaces.as_ref().map(|p| p.id)
    {
        return Err(Refusal::TimetableStale);
    }

    // The check reads the draft's slots; it does not depend on the flip.
    let slot_rows = slots::list(tx, id, timetable.effective_from).await?;
    let blocking = check::blocking(tx, id, &slot_rows).await?;
    let warnings = check::warnings(tx, id, None, today).await?;

    // The slots to compare with: the version replaced, or for a special version the regular one that
    // governs its first day.
    let base = match (&replaces, kind) {
        (Some(p), _) => Some(p.clone()),
        (None, Kind::Special) => governing_regular(tx, timetable.effective_from).await?,
        (None, Kind::Regular) => None,
    };
    let base_slots = match &base {
        Some(b) => slots::list(tx, b.id, timetable.effective_from).await?,
        None => Vec::new(),
    };

    // The flip, in the order the guards allow: the replaced version first (it leaves the "published"
    // exclusion), then the draft.
    let by = req.actor.membership_id;
    if let Some(p) = &replaces {
        tx.execute_typed(
            "UPDATE timetables SET status = 'superseded', effective_to = $2 WHERE id = $1",
            &[(&p.id, Type::UUID), (&timetable.effective_from, Type::DATE)],
        )
        .await
        .map_err(range_error)?;
    }
    let replaced_id = replaces.as_ref().map(|p| p.id);
    tx.execute_typed(
        "UPDATE timetables SET status = 'published', published_by = $2, published_at = now(), replaces_id = $3, publication_id = $4 WHERE id = $1",
        &[(&id, Type::UUID), (&by, Type::UUID), (&replaced_id, Type::UUID), (&publication_id, Type::UUID)],
    )
    .await
    .map_err(range_error)?;

    let mut ids = vec![id];
    ids.extend(base.as_ref().map(|b| b.id));
    let furthest = furthest_term(tx, &ids).await?;
    let from = timetable.effective_from;
    let to = affected_to(kind, from, timetable.effective_to, furthest);

    let (changes, teachers, groups) = changes_of(&base_slots, &slot_rows);
    let group_ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
    let (students, guardians) = audience_counts(tx, &group_ids, from, to).await?;
    let dry = reconcile::dry_run(tx, from, to).await?;

    Ok(Plan {
        timetable,
        replaces,
        affected_from: from,
        affected_to: to,
        changes,
        slots: slot_rows,
        teachers,
        groups,
        students,
        guardians,
        dry,
        check: Check { blocking, warnings },
    })
}

/// The preview of publishing a draft: the plan, with every change undone. Nothing is written; the
/// request's transaction is left as it was.
pub async fn preview(req: &Request<'_>, id: Uuid, today: NaiveDate, input: &PublishInput) -> Outcome<Plan> {
    req.tx.batch_execute("SAVEPOINT timetable_preview").await?;
    // The publication id is never stored: it only satisfies the deferred foreign key, which the rollback never checks.
    let result = plan(req, id, id, today, input).await;
    let undone = req.tx.batch_execute("ROLLBACK TO SAVEPOINT timetable_preview").await;
    let plan = result?;
    undone?;
    Ok(plan)
}

/// Ids only, for the publication row of feature 005's audience.
pub(crate) fn ids_of(named: &[Named]) -> Vec<Uuid> {
    let set: BTreeSet<Uuid> = named.iter().map(|n| n.id).collect();
    set.into_iter().collect()
}
