//! What a family and a week see of a change (066 FR-032 to FR-032c; research R10). The card is a read: the
//! lessons of a linked child that the families were told about, from timetable changes, 038's cancellations
//! and 039's extra sessions. When it shows is `domain::timetable_change::card_visible`.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::facts::week_of;
use crate::Result;
use crate::context::Request;
use crate::timetable::name_of;
use crate::timetable::reads::SessionView;

#[derive(Clone, Debug)]
pub struct Item {
    pub student_id: Uuid,
    pub child_name: String,
    /// `timetable_change`, `session_cancellation` or `extra_session`.
    pub source: String,
    pub source_id: Uuid,
    pub session_id: Uuid,
    pub group: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// The room, when it changed or the lesson is new.
    pub room: Option<String>,
    pub cancelled: bool,
    pub weekly_from: Option<NaiveDate>,
    pub old_date: Option<NaiveDate>,
    pub old_weekday: Option<i16>,
    pub old_start: Option<NaiveTime>,
    /// On the school's clock.
    pub told_at: NaiveDateTime,
    pub now: NaiveDateTime,
}

/// `$1`: the guardian's membership. Every told lesson that has not ended, nearest first, less what they closed.
const CARDS: &str = "\
WITH sc AS (SELECT id, timezone, (now() AT TIME ZONE timezone) AS now FROM schools WHERE id = (SELECT app.current_school_id())), \
kids AS (SELECT DISTINCT l.student_id, l.starts_on, l.ends_on FROM memberships m \
      JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id \
      JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL \
      JOIN sc ON sc.id = m.school_id \
     WHERE m.school_id = sc.id AND m.id = $1 AND daterange(l.starts_on, l.ends_on) @> sc.now::date), \
told AS (SELECT c.*, c.notices_at AT TIME ZONE sc.timezone AS told_at FROM timetable_changes c JOIN sc ON sc.id = c.school_id \
     WHERE c.notify_families AND c.notices_at <= now() AND c.created_at > now() - interval '400 days' \
       AND NOT EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = c.school_id AND u.undoes_id = c.id AND u.created_at < c.notices_at) \
       AND NOT (c.action = 'undo' AND EXISTS (SELECT 1 FROM timetable_changes o WHERE o.school_id = c.school_id AND o.id = c.undoes_id AND c.created_at < o.notices_at))), \
once AS ( \
    SELECT DISTINCT ON (x.session_id) 'timetable_change' AS source, c.id AS source_id, x.session_id, NULL::date AS weekly_from, \
           (x.applied_before->>'session_date')::date AS old_date, NULL::smallint AS old_weekday, (x.applied_before->>'start_time')::time AS old_start, \
           x.applied_before->>'room_id' AS old_room, x.applied_before ? 'room_id' AS had_room, false AS cancelled, c.told_at, c.created_at \
      FROM told c JOIN session_changes x ON x.school_id = c.school_id AND x.change_id = c.id \
     ORDER BY x.session_id, c.created_at DESC, x.id), \
weekly AS ( \
    SELECT DISTINCT ON (k.key) 'timetable_change', c.id, s.id, c.effective_from, NULL::date, o.weekday, o.start_time, \
           o.room_id::text, o.id IS NOT NULL, s.status IN ('cancelled', 'withdrawn'), c.told_at, c.created_at \
      FROM told c \
      CROSS JOIN LATERAL (SELECT DISTINCT (e->>'key')::uuid AS key FROM jsonb_array_elements( \
             CASE WHEN c.action = 'undo' THEN (SELECT p.replaced FROM timetable_changes p WHERE p.school_id = c.school_id AND p.id = c.undoes_id) ELSE c.replaced END) e \
             WHERE e ? 'key') k \
      LEFT JOIN LATERAL (SELECT sl.* FROM jsonb_array_elements(c.replaced) e JOIN timetable_slots sl ON sl.school_id = c.school_id AND sl.id = (e->>'slot')::uuid \
             WHERE (e->>'key')::uuid = k.key AND (sl.valid_from IS NULL OR sl.valid_from <= c.effective_from) ORDER BY sl.valid_from DESC NULLS LAST LIMIT 1) o ON true \
      CROSS JOIN LATERAL (SELECT se.* FROM sessions se WHERE se.school_id = c.school_id AND se.slot_key = k.key AND se.slot_date >= c.effective_from \
             ORDER BY se.status = 'withdrawn', se.slot_date LIMIT 1) s \
     WHERE c.scope = 'weekly' \
     ORDER BY k.key, c.created_at DESC), \
cancel AS ( \
    SELECT DISTINCT ON (k.session_id) 'session_cancellation', k.id, k.session_id, NULL::date, NULL::date, NULL::smallint, NULL::time, NULL::text, false, \
           k.kind = 'cancelled' AS cancelled, (k.created_at + CASE WHEN EXISTS (SELECT 1 FROM attendance_outbox o WHERE o.school_id = k.school_id \
                 AND o.dedupe_key = 'session_cancel:' || k.id::text AND o.not_before IS NOT NULL) THEN interval '5 minutes' ELSE interval '0' END) AT TIME ZONE sc.timezone, k.created_at \
      FROM session_cancellations k JOIN sc ON sc.id = k.school_id \
     WHERE k.notify_families AND k.created_at > now() - interval '60 days' \
     ORDER BY k.session_id, k.created_at DESC, k.id DESC), \
extra AS ( \
    SELECT DISTINCT ON (n.session_id) 'extra_session', n.session_id, n.session_id, NULL::date, NULL::date, NULL::smallint, NULL::time, NULL::text, true, \
           false, i.published_at AT TIME ZONE sc.timezone, i.published_at \
      FROM extra_session_notices n JOIN sc ON sc.id = n.school_id JOIN inbox_notices i ON i.school_id = n.school_id AND i.id = n.notice_id \
     WHERE n.kind <> 'cancel' AND i.published_at > now() - interval '60 days' \
     ORDER BY n.session_id, i.published_at DESC), \
items AS (SELECT * FROM once UNION ALL SELECT * FROM weekly \
          UNION ALL SELECT * FROM cancel WHERE cancelled UNION ALL SELECT * FROM extra) \
SELECT e.student_id, p.name_ar, p.name_latin, t.source, t.source_id, s.id, g.label, s.session_date, s.start_time, s.end_time, \
       CASE WHEN t.had_room AND s.room_id::text IS DISTINCT FROM t.old_room THEN rm.name END, \
       t.cancelled OR s.status = 'cancelled', t.weekly_from, t.old_date, t.old_weekday, t.old_start, t.told_at, sc.now \
  FROM items t \
  JOIN sc ON true \
  JOIN sessions s ON s.school_id = sc.id AND s.id = t.session_id \
  JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
  JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id AND daterange(e.starts_on, e.ends_on) @> s.session_date \
  JOIN kids ON kids.student_id = e.student_id AND daterange(kids.starts_on, kids.ends_on) @> s.session_date \
  JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
  JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
  LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
 WHERE s.session_date + s.end_time > sc.now \
   AND NOT EXISTS (SELECT 1 FROM family_change_dismissals d WHERE d.school_id = sc.id AND d.membership_id = $1 AND d.student_id = e.student_id \
         AND d.source = t.source::family_change_source AND d.source_id = t.source_id AND d.dismissed_at AT TIME ZONE sc.timezone >= t.told_at) \
 ORDER BY p.name_ar, e.student_id, s.session_date, s.start_time, s.id";

/// The told lessons of the guardian's children; the caller keeps those of the card's time window (FR-032a).
pub async fn told(req: &Request<'_>) -> Result<Vec<Item>> {
    let rows = req.tx.query_typed(CARDS, &[(&req.actor.membership_id, Type::UUID)]).await?;
    rows.iter()
        .map(|r| {
            Ok(Item {
                student_id: r.try_get(0)?,
                child_name: name_of(r.try_get(1)?, r.try_get(2)?),
                source: r.try_get(3)?,
                source_id: r.try_get(4)?,
                session_id: r.try_get(5)?,
                group: r.try_get(6)?,
                date: r.try_get(7)?,
                start: r.try_get(8)?,
                end: r.try_get(9)?,
                room: r.try_get(10)?,
                cancelled: r.try_get(11)?,
                weekly_from: r.try_get(12)?,
                old_date: r.try_get(13)?,
                old_weekday: r.try_get(14)?,
                old_start: r.try_get(15)?,
                told_at: r.try_get(16)?,
                now: r.try_get(17)?,
            })
        })
        .collect()
}

/// «فهمت»: hides the items for this guardian and child. `false` when the child is not theirs.
pub async fn dismiss(req: &Request<'_>, student: Uuid, items: &[(String, Uuid)]) -> Result<bool> {
    let (sources, ids): (Vec<&str>, Vec<Uuid>) = items.iter().map(|(s, i)| (s.as_str(), *i)).unzip();
    let rows = req
        .tx
        .query_typed(
            "WITH mine AS (SELECT 1 FROM memberships m JOIN schools sc ON sc.id = m.school_id \
                    JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id \
                    JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL \
                     AND daterange(l.starts_on, l.ends_on) @> (now() AT TIME ZONE sc.timezone)::date \
                   WHERE m.school_id = (SELECT app.current_school_id()) AND m.id = $1 AND l.student_id = $2 LIMIT 1), \
             done AS (INSERT INTO family_change_dismissals (school_id, membership_id, student_id, source, source_id) \
                   SELECT (SELECT app.current_school_id()), $1, $2, x.s::family_change_source, x.i FROM unnest($3::text[], $4::uuid[]) AS x(s, i), mine \
                   ON CONFLICT (school_id, membership_id, student_id, source, source_id) DO UPDATE SET dismissed_at = now()) \
             SELECT EXISTS (SELECT 1 FROM mine)",
            &[(&req.actor.membership_id, Type::UUID), (&student, Type::UUID), (&sources, Type::TEXT_ARRAY), (&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Marks the moved lessons of a week (FR-032c): one changed this time only keeps its planned day; a weekly change
/// shows what was usual before it on the first lesson only. The existing marks then say what changed.
pub async fn mark(tx: &impl GenericClient, ids: &[Uuid], views: &mut [SessionView]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let rows = tx
        .query_typed(
            "SELECT s.id, s.slot_date, o.weekday, o.start_time, o.end_time, o.room_id, rm.name, o.teacher_id, p.name_ar, p.name_latin, sc.weekend_days \
               FROM sessions s JOIN schools sc ON sc.id = s.school_id \
               LEFT JOIN LATERAL ( \
                   SELECT sl.* FROM timetable_changes c \
                     CROSS JOIN LATERAL jsonb_array_elements(c.replaced) e \
                     JOIN timetable_slots sl ON sl.school_id = c.school_id AND sl.id = (e->>'slot')::uuid \
                    WHERE c.school_id = s.school_id AND c.scope = 'weekly' AND c.action <> 'undo' AND (e->>'key')::uuid = s.slot_key \
                      AND c.effective_from <= s.slot_date AND (sl.valid_from IS NULL OR sl.valid_from <= c.effective_from) \
                      AND NOT EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = c.school_id AND u.undoes_id = c.id) \
                      AND NOT EXISTS (SELECT 1 FROM sessions f WHERE f.school_id = s.school_id AND f.slot_key = s.slot_key \
                            AND f.slot_date >= c.effective_from AND f.slot_date < s.slot_date AND f.status <> 'withdrawn') \
                    ORDER BY c.created_at DESC, sl.valid_from DESC NULLS LAST LIMIT 1) o ON true \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = o.room_id \
               LEFT JOIN staff st ON st.school_id = s.school_id AND st.id = o.teacher_id \
               LEFT JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY ($1) AND (s.slot_date <> s.session_date OR o.id IS NOT NULL)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    for r in &rows {
        let id: Uuid = r.try_get(0)?;
        let Some(v) = views.iter_mut().find(|v| v.id == id) else { continue };
        let planned: NaiveDate = r.try_get(1)?;
        let before = match r.try_get::<_, Option<i16>>(2)? {
            Some(day) => {
                let (ar, latin): (Option<String>, Option<String>) = (r.try_get(8)?, r.try_get(9)?);
                v.usual_start = r.try_get(3)?;
                v.usual_end = r.try_get(4)?;
                v.usual_room_id = r.try_get(5)?;
                v.usual_room_name = r.try_get(6)?;
                v.usual_teacher_id = r.try_get(7)?;
                v.usual_teacher_name = (ar.is_some() || latin.is_some()).then(|| name_of(ar, latin));
                let week_start = domain::calendar::week_start(&r.try_get::<_, Vec<i16>>(10)?);
                week_of(v.date, week_start) + chrono::Days::new((day - week_start).rem_euclid(7) as u64)
            }
            None => planned,
        };
        v.moved_from = (before != v.date).then_some(before);
    }
    Ok(())
}
