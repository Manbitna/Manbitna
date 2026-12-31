//! Telling people about a change (066 R8; FR-028 to FR-030): one feature alert for the teachers and one for the
//! families, ready when the change's `notices_at` comes. Who is in each, and whether there is anything left to
//! say, is read when it is sent (`db::inbox`, `timetable_change_scope.sql`).

use domain::notifications::Event;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::Request;

/// Writes the alerts of `changes` (one confirmation, or one publication) in one statement and returns their ids.
/// `family: None` for no families' alert; a change with the box unticked has none either.
pub(crate) async fn tell(req: &Request<'_>, changes: &[Uuid], teachers: bool, family: Option<Event>) -> Result<Vec<Uuid>> {
    let changes = changes.to_vec();
    let family = family.map(Event::code);
    let rows = req
        .tx
        .query_typed(
            "WITH c AS (SELECT * FROM timetable_changes WHERE school_id = (SELECT app.current_school_id()) AND id = ANY ($1)), \
             k AS MATERIALIZED (SELECT v.version, v.event, v.category, app.uuid_v7() AS id, (SELECT max(notices_at) FROM c) AS ready \
                     FROM (VALUES (0, 'session_changed_by_office', 'cover_action', $2::boolean), (1, $3::text, 'school_notices', $3::text IS NOT NULL)) \
                          AS v(version, event, category, wanted) \
                    WHERE v.wanted AND EXISTS (SELECT FROM c WHERE v.version = 0 OR c.notify_families)), \
             i AS (INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at, event, category, actor_id) \
                   SELECT k.id, (SELECT app.current_school_id()), 1, 'publication', 'timetable_change', k.ready, k.event, k.category, \
                          (SELECT app.current_membership_id()) FROM k RETURNING id), \
             s AS (INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id, source_version) \
                   SELECT c.school_id, k.id, 'timetable_changes', c.id, k.version FROM k CROSS JOIN c WHERE k.version = 0 OR c.notify_families) \
             SELECT id FROM i",
            &[(&changes, Type::UUID_ARRAY), (&teachers, Type::BOOL), (&family, Type::TEXT)],
        )
        .await?;
    rows.iter().map(|r| r.try_get(0).map_err(Into::into)).collect()
}

/// The families' event of a change (FR-033a: soon wins, the phone shows it at once).
pub(crate) fn family_event(undo: bool, soon: bool, weekly: bool) -> Event {
    match (undo, soon, weekly) {
        (_, true, _) => Event::LessonChangedSoon,
        (true, _, _) => Event::LessonChangeUndone,
        (_, _, true) => Event::LessonChangedWeekly,
        _ => Event::LessonChanged,
    }
}
