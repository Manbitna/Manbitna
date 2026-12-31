//! Cloning a version (feature 003 US4 T077; research R2): every slot of the source is copied in one
//! `INSERT … SELECT`, keeping its `slot_key` (so the sessions of an unchanged slot keep their ids when
//! the clone is published) and getting a new id and revision 1.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// Copies the slots of `from` that have not been removed and hold on the draft's first day into the draft `to`, as `by`. Returns how many.
pub async fn clone_slots(tx: &impl GenericClient, from: Uuid, to: Uuid, by: Uuid) -> Result<u64> {
    Ok(tx
        .execute_typed(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
             SELECT app.uuid_v7(), s.school_id, $2, s.slot_key, s.group_id, s.weekday, s.start_time, s.end_time, s.teacher_id, s.room_id, $3, $3 \
               FROM timetable_slots s \
               JOIN timetables d ON d.school_id = s.school_id AND d.id = $2 \
              WHERE s.timetable_id = $1 AND s.removed_at IS NULL \
                AND (s.valid_from IS NULL OR s.valid_from <= d.effective_from) \
                AND (s.valid_to IS NULL OR d.effective_from < s.valid_to)",
            &[(&from, Type::UUID), (&to, Type::UUID), (&by, Type::UUID)],
        )
        .await?)
}
