//! Slots of a draft timetable (feature 003 US4 T076; data-model.md `Timetable slot`; FR-011, FR-012;
//! research R3, R13).
//!
//! `create`, `update` and `remove` validate, write and compute the warnings in one go. One query reads
//! everything the rules need (the version, the group and its programme and term, the teacher's stint
//! and assignment, the room, and whether the group, the room or the teacher is already booked then);
//! the write is one statement; the warnings of the saved slot are one more. The database stays the
//! judge of double booking: the three exclusion constraints refuse a booking the flags missed (two
//! office users at once), and only then is the refusal generic. A refused slot names what it clashes
//! with: the rows are fetched when the flags say there is a clash.
//!
//! A slot is never edited once its timetable is published (a trigger, for every role); the repository
//! says `not_a_draft` before the trigger has to. An update sends the `revision` it read
//! (`stale_revision`). Changing the **group** of a slot is a new slot (a new key): the sessions of the
//! old key keep the group they were created for (a session's group never changes), so the old slot is
//! removed from the draft and a new one takes its place.

use chrono::{NaiveDate, NaiveTime};
use domain::staff::active_on;
use domain::timetable::{Clash, ClashResource, Warning};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, check, constraint_of, name_of};
use crate::context::Request;
use crate::{Error, Result};

/// A slot with the names a page or the API shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotRow {
    pub id: Uuid,
    pub timetable_id: Uuid,
    pub slot_key: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub weekday: i16,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub teacher_name: Option<String>,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub revision: i32,
}

impl SlotRow {
    /// The slot as the pure rules see it.
    pub fn data(&self) -> domain::timetable::SlotData {
        domain::timetable::SlotData { id: self.id, slot_key: self.slot_key, group_id: self.group_id, weekday: self.weekday, start: self.start_time, end: self.end_time, teacher_id: self.teacher_id, room_id: self.room_id }
    }
}

/// The columns of [`SlotRow`], and the joins that name them (`SELECT {SLOT_COLUMNS} {SLOT_FROM} WHERE …`).
pub(crate) const SLOT_COLUMNS: &str = "sl.id, sl.timetable_id, sl.slot_key, sl.group_id, g.label, sl.weekday, sl.start_time, sl.end_time, \
            sl.teacher_id, pn.name_ar, pn.name_latin, sl.room_id, rm.name, sl.revision";

/// The tables of [`SLOT_COLUMNS`].
pub(crate) const SLOT_FROM: &str = "FROM timetable_slots sl \
       JOIN groups g ON g.school_id = sl.school_id AND g.id = sl.group_id \
       LEFT JOIN staff st ON st.school_id = sl.school_id AND st.id = sl.teacher_id \
       LEFT JOIN persons pn ON pn.school_id = st.school_id AND pn.id = st.person_id \
       LEFT JOIN rooms rm ON rm.school_id = sl.school_id AND rm.id = sl.room_id";

pub(crate) fn slot_of(r: &tokio_postgres::Row) -> Result<SlotRow> {
    let teacher_id: Option<Uuid> = r.try_get(8)?;
    Ok(SlotRow {
        id: r.try_get(0)?,
        timetable_id: r.try_get(1)?,
        slot_key: r.try_get(2)?,
        group_id: r.try_get(3)?,
        group_label: r.try_get(4)?,
        weekday: r.try_get(5)?,
        start_time: r.try_get(6)?,
        end_time: r.try_get(7)?,
        teacher_id,
        teacher_name: if teacher_id.is_some() { Some(name_of(r.try_get(9)?, r.try_get(10)?)) } else { None },
        room_id: r.try_get(11)?,
        room_name: r.try_get(12)?,
        revision: r.try_get(13)?,
    })
}

/// The slots of a version (not removed) that hold on `on`, by day and time. A weekly change (066) leaves the
/// earlier row of a slot in the version, so every reader says which day it means.
pub async fn list(tx: &impl GenericClient, timetable_id: Uuid, on: NaiveDate) -> Result<Vec<SlotRow>> {
    let rows = tx.query_typed(&format!("SELECT {SLOT_COLUMNS} {SLOT_FROM} WHERE sl.timetable_id = $1 AND sl.removed_at IS NULL \
        AND (sl.valid_from IS NULL OR sl.valid_from <= $2) AND (sl.valid_to IS NULL OR $2 < sl.valid_to) ORDER BY sl.weekday, sl.start_time, g.label, sl.id"), &[(&timetable_id, Type::UUID), (&on, Type::DATE)]).await?;
    rows.iter().map(slot_of).collect()
}

#[derive(Clone, Debug)]
pub struct PreviewSlot {
    pub slot: SlotRow,
    pub programme_id: Uuid,
    pub term_from: NaiveDate,
    pub term_to: NaiveDate,
    /// The days this row of the slot holds (066).
    pub valid_from: Option<NaiveDate>,
    pub valid_to: Option<NaiveDate>,
}

/// All preview slots in one round trip, retaining the term and programme for dated-day filtering.
pub async fn list_many(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Vec<PreviewSlot>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {SLOT_COLUMNS}, g.programme_id, g.active_from, g.active_until, sl.valid_from, sl.valid_to {SLOT_FROM} \
           WHERE sl.school_id = (SELECT app.current_school_id()) AND sl.timetable_id = ANY($1::uuid[]) AND sl.removed_at IS NULL \
           ORDER BY sl.timetable_id, sl.weekday, sl.start_time, g.label, sl.id"
            ),
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(|r| Ok(PreviewSlot { slot: slot_of(r)?, programme_id: r.try_get(14)?, term_from: r.try_get(15)?, term_to: r.try_get(16)?, valid_from: r.try_get(17)?, valid_to: r.try_get(18)? })).collect()
}

/// One slot that has not been removed.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<SlotRow>> {
    let rows = tx.query_typed(&format!("SELECT {SLOT_COLUMNS} {SLOT_FROM} WHERE sl.id = $1 AND sl.removed_at IS NULL"), &[(&id, Type::UUID)]).await?;
    rows.first().map(slot_of).transpose()
}

/// A slot to add to a draft.
#[derive(Clone, Debug)]
pub struct NewSlot {
    pub id: Uuid,
    /// A new slot gets a new key; a clone copies the key (versions.rs).
    pub slot_key: Uuid,
    pub timetable_id: Uuid,
    pub group_id: Uuid,
    pub weekday: i16,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

/// What an update changes; `None` keeps the value, `Some(None)` clears a teacher or a room.
#[derive(Clone, Debug, Default)]
pub struct SlotChange {
    pub group_id: Option<Uuid>,
    pub weekday: Option<i16>,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub teacher_id: Option<Option<Uuid>>,
    pub room_id: Option<Option<Uuid>>,
}

/// A saved slot with its warnings.
#[derive(Clone, Debug)]
pub struct Saved {
    pub slot: SlotRow,
    pub warnings: Vec<Warning>,
}

/// Everything the rules of a slot need, read in one query.
struct Context {
    status: String,
    effective_from: NaiveDate,
    effective_to: Option<NaiveDate>,
    group_found: bool,
    group_archived: bool,
    teaching_days: Vec<i16>,
    term_starts: Option<NaiveDate>,
    term_ends: Option<NaiveDate>,
    teacher_found: bool,
    teacher_starts: Option<NaiveDate>,
    teacher_ends: Option<NaiveDate>,
    teacher_assigned: bool,
    room_found: bool,
    room_archived: bool,
    group_clash: bool,
    room_clash: bool,
    teacher_clash: bool,
}

const CONTEXT_SQL: &str = "\
SELECT t.status::text, t.effective_from, t.effective_to, \
       gr.id IS NOT NULL, coalesce(gr.archived_at IS NOT NULL, false), \
       coalesce(p.teaching_days, ARRAY(SELECT d::smallint FROM generate_series(1, 7) AS d WHERE NOT d = ANY (s.weekend_days))), \
       gr.active_from, gr.active_until, \
       st.id IS NOT NULL, st.starts_on, st.ends_on, \
       EXISTS (SELECT 1 FROM teaching_assignments a WHERE a.group_id = $2 AND a.staff_id = $3 \
                 AND daterange(a.starts_on, a.ends_on) && daterange(t.effective_from, t.effective_to)), \
       rm.id IS NOT NULL, coalesce(rm.archived_at IS NOT NULL, false), \
       EXISTS (SELECT 1 FROM timetable_slots x WHERE x.timetable_id = t.id AND x.removed_at IS NULL AND x.weekday = $5 \
                 AND x.id IS DISTINCT FROM $8 AND x.start_time < $7 AND $6 < x.end_time AND x.group_id = $2), \
       EXISTS (SELECT 1 FROM timetable_slots x WHERE x.timetable_id = t.id AND x.removed_at IS NULL AND x.weekday = $5 \
                 AND x.id IS DISTINCT FROM $8 AND x.start_time < $7 AND $6 < x.end_time AND x.room_id = $4), \
       EXISTS (SELECT 1 FROM timetable_slots x WHERE x.timetable_id = t.id AND x.removed_at IS NULL AND x.weekday = $5 \
                 AND x.id IS DISTINCT FROM $8 AND x.start_time < $7 AND $6 < x.end_time AND x.teacher_id = $3) \
  FROM timetables t \
  JOIN schools s ON s.id = t.school_id \
  LEFT JOIN groups gr ON gr.id = $2 \
  LEFT JOIN programmes p ON p.school_id = gr.school_id AND p.id = gr.programme_id \
  LEFT JOIN staff st ON st.id = $3 \
  LEFT JOIN rooms rm ON rm.id = $4 \
 WHERE t.id = $1 \
   FOR SHARE OF t";

#[allow(clippy::too_many_arguments)]
async fn context(tx: &impl GenericClient, timetable_id: Uuid, group_id: Uuid, teacher_id: Option<Uuid>, room_id: Option<Uuid>, weekday: i16, start: NaiveTime, end: NaiveTime, exclude: Option<Uuid>) -> Result<Option<Context>> {
    let rows = tx
        .query_typed(CONTEXT_SQL, &[(&timetable_id, Type::UUID), (&group_id, Type::UUID), (&teacher_id, Type::UUID), (&room_id, Type::UUID), (&weekday, Type::INT2), (&start, Type::TIME), (&end, Type::TIME), (&exclude, Type::UUID)])
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    Ok(Some(Context {
        status: r.try_get(0)?,
        effective_from: r.try_get(1)?,
        effective_to: r.try_get(2)?,
        group_found: r.try_get(3)?,
        group_archived: r.try_get(4)?,
        teaching_days: r.try_get(5)?,
        term_starts: r.try_get(6)?,
        term_ends: r.try_get(7)?,
        teacher_found: r.try_get(8)?,
        teacher_starts: r.try_get(9)?,
        teacher_ends: r.try_get(10)?,
        teacher_assigned: r.try_get(11)?,
        room_found: r.try_get(12)?,
        room_archived: r.try_get(13)?,
        group_clash: r.try_get(14)?,
        room_clash: r.try_get(15)?,
        teacher_clash: r.try_get(16)?,
    }))
}

/// The slot's values after the rules of a draft, or the first refusal.
struct Values {
    group_id: Uuid,
    weekday: i16,
    start: NaiveTime,
    end: NaiveTime,
    teacher_id: Option<Uuid>,
    room_id: Option<Uuid>,
}

impl Context {
    /// The refusals that need no second look at the database, in the order the contract lists them.
    /// `room_unchanged` and `teacher_unchanged` let a slot keep a room archived since and a teacher who has left
    /// (FR-024); the check before publishing still names them.
    fn refuse(&self, v: &Values, room_unchanged: bool, teacher_unchanged: bool) -> Option<Refusal> {
        if self.status != "draft" {
            return Some(Refusal::NotADraft);
        }
        if !self.group_found {
            return Some(Refusal::UnknownReference("group_id"));
        }
        if self.group_archived {
            return Some(Refusal::GroupArchived);
        }
        // The group's term overlaps the version's dates: [term) with [from, to).
        if let (Some(ts), Some(te)) = (self.term_starts, self.term_ends) {
            let before_end = self.effective_to.is_none_or(|to| ts < to);
            if !(before_end && self.effective_from < te) {
                return Some(Refusal::GroupTermOutside);
            }
        }
        if !self.teaching_days.contains(&v.weekday) {
            return Some(Refusal::OutsideTeachingDays);
        }
        if v.teacher_id.is_some() && !teacher_unchanged {
            if !self.teacher_found {
                return Some(Refusal::UnknownReference("teacher_id"));
            }
            let starts = self.teacher_starts.unwrap_or(self.effective_from);
            if !active_on(starts, self.teacher_ends, self.effective_from) {
                return Some(Refusal::TeacherInactive);
            }
            if !self.teacher_assigned {
                return Some(Refusal::TeacherNotAssigned);
            }
        }
        if v.room_id.is_some() && (!self.room_found || (self.room_archived && !room_unchanged)) {
            return Some(Refusal::UnknownReference("room_id"));
        }
        None
    }

    fn clashes(&self) -> bool {
        self.group_clash || self.room_clash || self.teacher_clash
    }
}

/// The rows a booking clashes with, one entry per clashing resource and slot, named for the message.
async fn clash_rows(tx: &impl GenericClient, timetable_id: Uuid, v: &Values, exclude: Option<Uuid>) -> Result<Vec<Clash>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {SLOT_COLUMNS} {SLOT_FROM} WHERE sl.timetable_id = $1 AND sl.removed_at IS NULL AND sl.weekday = $2 \
                   AND sl.id IS DISTINCT FROM $3 AND sl.start_time < $5 AND $4 < sl.end_time \
                   AND (sl.group_id = $6 OR (sl.room_id IS NOT NULL AND sl.room_id = $7) OR (sl.teacher_id IS NOT NULL AND sl.teacher_id = $8)) \
                 ORDER BY sl.start_time, sl.id"
            ),
            &[(&timetable_id, Type::UUID), (&v.weekday, Type::INT2), (&exclude, Type::UUID), (&v.start, Type::TIME), (&v.end, Type::TIME), (&v.group_id, Type::UUID), (&v.room_id, Type::UUID), (&v.teacher_id, Type::UUID)],
        )
        .await?;
    let mut out = Vec::new();
    for r in &rows {
        let other = slot_of(r)?;
        let mut push = |resource, resource_id, resource_name: String| {
            out.push(Clash { resource, resource_id, resource_name, slot_id: Some(other.id), session_id: None, group_label: other.group_label.clone(), weekday: other.weekday, date: None, start: other.start_time, end: other.end_time });
        };
        if other.group_id == v.group_id {
            push(ClashResource::Group, Some(other.group_id), other.group_label.clone());
        }
        if v.room_id.is_some() && other.room_id == v.room_id {
            push(ClashResource::Room, other.room_id, other.room_name.clone().unwrap_or_default());
        }
        if v.teacher_id.is_some() && other.teacher_id == v.teacher_id {
            push(ClashResource::Teacher, other.teacher_id, other.teacher_name.clone().unwrap_or_default());
        }
    }
    Ok(out)
}

/// What the database said when the constraints, not the flags, caught a double booking (two office
/// users at once): the transaction is spent, so the refusal carries no rows.
fn classify(e: tokio_postgres::Error) -> Refusal {
    match constraint_of(&e) {
        Some(("23P01", c)) if ClashResource::from_constraint(c).is_some() => Refusal::SlotClash(Vec::new()),
        Some(("23514", "timetable_slots_draft_only")) => Refusal::NotADraft,
        _ => Refusal::Db(Error::Postgres(e)),
    }
}

/// Adds a slot to a draft. The refusals: `not_a_draft`, an unknown or archived group, the group's
/// term outside the version, `outside_teaching_days`, `teacher_inactive`, `teacher_not_assigned`, an
/// unknown room, and `slot_clash` naming what is booked. Warnings (availability, student overlap, no
/// teacher or room, …) come back with the slot and never block.
pub async fn create(req: &Request<'_>, today: NaiveDate, new: &NewSlot) -> Outcome<Saved> {
    let ctx = context(&req.tx, new.timetable_id, new.group_id, new.teacher_id, new.room_id, new.weekday, new.start_time, new.end_time, None).await?.ok_or(Refusal::NotFound)?;
    let values = Values { group_id: new.group_id, weekday: new.weekday, start: new.start_time, end: new.end_time, teacher_id: new.teacher_id, room_id: new.room_id };
    if let Some(refusal) = ctx.refuse(&values, false, false) {
        return Err(refusal);
    }
    if ctx.clashes() {
        return Err(Refusal::SlotClash(clash_rows(&req.tx, new.timetable_id, &values, None).await?));
    }
    insert(req, new).await?;
    saved(req, today, new.id, new.timetable_id).await
}

async fn insert(req: &Request<'_>, new: &NewSlot) -> Outcome<()> {
    let by = req.actor.membership_id;
    req.tx
        .execute_typed(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)",
            &[
                (&new.id, Type::UUID),
                (&new.timetable_id, Type::UUID),
                (&new.slot_key, Type::UUID),
                (&new.group_id, Type::UUID),
                (&new.weekday, Type::INT2),
                (&new.start_time, Type::TIME),
                (&new.end_time, Type::TIME),
                (&new.teacher_id, Type::UUID),
                (&new.room_id, Type::UUID),
                (&by, Type::UUID),
            ],
        )
        .await
        .map_err(classify)?;
    Ok(())
}

async fn saved(req: &Request<'_>, today: NaiveDate, id: Uuid, timetable_id: Uuid) -> Outcome<Saved> {
    let slot = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    let warnings = check::warnings(&req.tx, timetable_id, Some(id), today).await?;
    Ok(Saved { slot, warnings })
}

/// A slot's row with the status of its version, for an update or a removal.
async fn current(tx: &impl GenericClient, id: Uuid) -> Outcome<(SlotRow, String)> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {SLOT_COLUMNS}, t.status::text {SLOT_FROM} \
                   JOIN timetables t ON t.school_id = sl.school_id AND t.id = sl.timetable_id \
                  WHERE sl.id = $1 AND sl.removed_at IS NULL"
            ),
            &[(&id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    Ok((slot_of(row)?, row.try_get(14)?))
}

/// Changes a slot of a draft. `revision` is the revision the caller read: if the slot has moved on,
/// the answer is `stale_revision` (research R13). A new group makes a new slot (see the module).
pub async fn update(req: &Request<'_>, today: NaiveDate, id: Uuid, revision: i32, change: &SlotChange, new_ids: (Uuid, Uuid)) -> Outcome<Saved> {
    let (old, status) = current(&req.tx, id).await?;
    if status != "draft" {
        return Err(Refusal::NotADraft);
    }
    if old.revision != revision {
        return Err(Refusal::StaleRevision);
    }
    let values = Values {
        group_id: change.group_id.unwrap_or(old.group_id),
        weekday: change.weekday.unwrap_or(old.weekday),
        start: change.start_time.unwrap_or(old.start_time),
        end: change.end_time.unwrap_or(old.end_time),
        teacher_id: change.teacher_id.unwrap_or(old.teacher_id),
        room_id: change.room_id.unwrap_or(old.room_id),
    };
    if values.start >= values.end {
        return Err(Refusal::Invalid("end_time", "timetable-error-time-order"));
    }
    let ctx = context(&req.tx, old.timetable_id, values.group_id, values.teacher_id, values.room_id, values.weekday, values.start, values.end, Some(id)).await?.ok_or(Refusal::NotFound)?;
    if let Some(refusal) = ctx.refuse(&values, values.room_id == old.room_id, values.teacher_id == old.teacher_id && values.group_id == old.group_id) {
        return Err(refusal);
    }
    if ctx.clashes() {
        return Err(Refusal::SlotClash(clash_rows(&req.tx, old.timetable_id, &values, Some(id)).await?));
    }
    let by = req.actor.membership_id;
    if values.group_id != old.group_id {
        // A new group is a new slot: remove the old one (checking the revision), add the new one.
        let removed = req
            .tx
            .execute_typed("UPDATE timetable_slots SET removed_at = now(), updated_by = $3 WHERE id = $1 AND revision = $2 AND removed_at IS NULL", &[(&id, Type::UUID), (&revision, Type::INT4), (&by, Type::UUID)])
            .await
            .map_err(classify)?;
        if removed == 0 {
            return Err(Refusal::StaleRevision);
        }
        let (new_id, new_key) = new_ids;
        let new = NewSlot {
            id: new_id,
            slot_key: new_key,
            timetable_id: old.timetable_id,
            group_id: values.group_id,
            weekday: values.weekday,
            start_time: values.start,
            end_time: values.end,
            teacher_id: values.teacher_id,
            room_id: values.room_id,
        };
        insert(req, &new).await?;
        return saved(req, today, new_id, old.timetable_id).await;
    }
    let changed = req
        .tx
        .execute_typed(
            "UPDATE timetable_slots SET weekday = $3, start_time = $4, end_time = $5, teacher_id = $6, room_id = $7, updated_by = $8 \
              WHERE id = $1 AND revision = $2 AND removed_at IS NULL",
            &[(&id, Type::UUID), (&revision, Type::INT4), (&values.weekday, Type::INT2), (&values.start, Type::TIME), (&values.end, Type::TIME), (&values.teacher_id, Type::UUID), (&values.room_id, Type::UUID), (&by, Type::UUID)],
        )
        .await
        .map_err(classify)?;
    if changed == 0 {
        return Err(Refusal::StaleRevision);
    }
    saved(req, today, id, old.timetable_id).await
}

/// A lesson hour and what it becomes.
#[derive(Clone, Copy, Debug)]
pub struct HourChange {
    pub was: (NaiveTime, NaiveTime),
    pub now: (NaiveTime, NaiveTime),
}

/// Changes the lesson hours of a draft: every lesson of an old hour takes the new one, on every day, in one
/// statement (066 FR-039). A lesson that matches no hour is left alone. Returns how many lessons moved.
pub async fn change_hours(req: &Request<'_>, id: Uuid, hours: &[HourChange]) -> Outcome<u64> {
    let timetable = crate::timetable::versions::get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if timetable.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    if hours.iter().any(|h| h.now.0 >= h.now.1) {
        return Err(Refusal::Invalid("end_time", "timetable-error-time-order"));
    }
    let column = |f: fn(&HourChange) -> NaiveTime| hours.iter().map(f).collect::<Vec<_>>();
    let by = req.actor.membership_id;
    req.tx
        .execute_typed(
            "UPDATE timetable_slots x SET start_time = h.new_start, end_time = h.new_end, updated_by = $6 \
               FROM unnest($2::time[], $3::time[], $4::time[], $5::time[]) AS h(old_start, old_end, new_start, new_end) \
              WHERE x.timetable_id = $1 AND x.removed_at IS NULL AND x.start_time = h.old_start AND x.end_time = h.old_end \
                AND (h.old_start, h.old_end) IS DISTINCT FROM (h.new_start, h.new_end)",
            &[
                (&id, Type::UUID),
                (&column(|h| h.was.0), Type::TIME_ARRAY),
                (&column(|h| h.was.1), Type::TIME_ARRAY),
                (&column(|h| h.now.0), Type::TIME_ARRAY),
                (&column(|h| h.now.1), Type::TIME_ARRAY),
                (&by, Type::UUID),
            ],
        )
        .await
        .map_err(classify)
}

/// Puts one lesson of a draft back as the timetable it was copied from has it (066 FR-040): `was` is that row,
/// none for a lesson the draft added.
pub async fn reset(req: &Request<'_>, id: Uuid, slot_key: Uuid, was: Option<&SlotRow>, new_id: Uuid) -> Outcome<()> {
    let timetable = crate::timetable::versions::get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if timetable.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    let by = req.actor.membership_id;
    req.tx
        .execute_typed(
            "UPDATE timetable_slots SET removed_at = now(), updated_by = $3 WHERE timetable_id = $1 AND slot_key = $2 AND removed_at IS NULL",
            &[(&id, Type::UUID), (&slot_key, Type::UUID), (&by, Type::UUID)],
        )
        .await
        .map_err(classify)?;
    let Some(s) = was else { return Ok(()) };
    let new = NewSlot { id: new_id, slot_key, timetable_id: id, group_id: s.group_id, weekday: s.weekday, start_time: s.start_time, end_time: s.end_time, teacher_id: s.teacher_id, room_id: s.room_id };
    insert(req, &new).await
}

/// Removes a slot from a draft (`removed_at`; the row stays for the trail of who made it).
pub async fn remove(req: &Request<'_>, id: Uuid, revision: i32) -> Outcome<()> {
    let (old, status) = current(&req.tx, id).await?;
    if status != "draft" {
        return Err(Refusal::NotADraft);
    }
    if old.revision != revision {
        return Err(Refusal::StaleRevision);
    }
    let by = req.actor.membership_id;
    let removed = req
        .tx
        .execute_typed("UPDATE timetable_slots SET removed_at = now(), updated_by = $3 WHERE id = $1 AND revision = $2 AND removed_at IS NULL", &[(&id, Type::UUID), (&revision, Type::INT4), (&by, Type::UUID)])
        .await
        .map_err(classify)?;
    if removed == 0 {
        return Err(Refusal::StaleRevision);
    }
    Ok(())
}

/// The week a draft covers, from the school's first teaching day: the weekdays of the slots and of the
/// programmes in view, for the editor's tabs. Weekend days appear only when a slot or a programme uses them.
pub async fn programme_days(tx: &impl GenericClient) -> Result<Vec<i16>> {
    let rows = tx.query_typed("SELECT DISTINCT d FROM programmes p, LATERAL unnest(coalesce(p.teaching_days, '{}')) AS d WHERE p.enabled", &[]).await?;
    rows.iter().map(|r| Ok(r.try_get::<_, i16>(0)?)).collect()
}
