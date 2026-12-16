//! Outbox recovery and discreet background alert dispatch for 031 conversations
//! (FR-007, FR-009–010). Never puts message content or names in queue or alert payloads.

use db::context::{active_school_ids, begin_job};
use db::conversations::outbox;
use uuid::Uuid;

use crate::conversations::live::{LiveHandle, MAX_WAKE_TAGS};
use crate::http::{Db, uuid_v7};
use crate::jobs::{JobError, sweep_schools};

const MAX_ATTEMPTS: i16 = 6;
const SWEEP_PER_SCHOOL: i64 = 20;

/// Sweeps pending `conversation_delivery_outbox` rows across active schools.
/// Live rows trigger bounded DO wakes; push rows dispatch discreet alerts (demo mailbox in demo builds).
pub async fn sweep_outbox(
    db: &Db,
    live: &LiveHandle,
    secret: &str,
    now_ms: u64,
) -> Result<usize, JobError> {
    let mut processed = 0usize;
    let mut conn = db.lease().await.map_err(|e| JobError(e.to_string()))?;
    let schools = active_school_ids(&*conn).await?;
    for school_id in sweep_schools(&schools, now_ms) {
        let job = begin_job(&mut conn, school_id, uuid_v7(now_ms))
            .await
            .map_err(|e| JobError(e.to_string()))?;
        let rows = outbox::pending_for_school(&job.tx, MAX_ATTEMPTS, SWEEP_PER_SCHOOL)
            .await
            .map_err(|e| JobError(format!("{e:?}")))?;

        let mut wakes: Vec<Vec<Uuid>> = Vec::new();
        for row in rows {
            let batch = outbox::next_dispatch_batch(
                &job.tx,
                row.conversation_id,
                &row.channel,
                row.cursor_membership_id,
                MAX_WAKE_TAGS as i64,
            )
            .await
            .map_err(|e| JobError(format!("{e:?}")))?;

            let next_cursor = batch.last().copied();
            let complete = batch.len() < MAX_WAKE_TAGS;

            if row.channel == "live" && !batch.is_empty() {
                wakes.push(batch);
            } else if row.channel == "push" && !batch.is_empty() {
                #[cfg(feature = "demo")]
                {
                    let tr = i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
                    let title = tr.t("conversations-alert-title");
                    let body = tr.t("conversations-alert-body");
                    for member_id in &batch {
                        let _ = db::demo::store_inbox_message(
                            &job.tx,
                            uuid_v7(now_ms),
                            "conversation_push",
                            &format!("member:{member_id}"),
                            &title,
                            &body,
                        )
                        .await;
                    }
                }
            }

            outbox::mark_attempt(&job.tx, row.id, next_cursor, complete)
                .await
                .map_err(|e| JobError(format!("{e:?}")))?;
            processed += 1;
        }
        job.commit().await.map_err(|e| JobError(e.to_string()))?;

        for targets in wakes {
            live.wake_members(secret, school_id, &targets).await;
        }
    }
    Ok(processed)
}
