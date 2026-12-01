//! `EVENTS_QUEUE` on Workers (feature 004 T036; research R12, R18, R19): the producer.
//!
//! 004 writes its events to the outbox in the same transaction as the change; after the commit a handler
//! calls [`after_commit`], which puts `{school_id, outbox_ids[<= 25]}` on the queue and records the time on
//! the rows (`app::jobs::enqueue_events`). The every-tick job `outbox_sweep` (`schedule.rs`) re-enqueues what
//! was never processed. **There is no consumer here**: feature 005 adds it, resolving the recipients at
//! delivery. A queue with no consumer keeps its messages, and the sweep's cap of six attempts per row bounds
//! what that costs.
//!
//! The queue is declared in `infra/modules/cloudflare` (with its dead-letter queue) and rendered into
//! `wrangler.jsonc` as the producer binding [`BINDING`] by `tools/deploy/render-wrangler.sh`; the in-process
//! equivalent of local development is in `crates/devserver/src/main.rs`.

use app::http::{BoxFuture, Db};
use app::jobs::{EventsJobs, EventsMessage, JobError};
use app::mail::QueueError;
use app::jobs::Uuid;
use worker::send::{SendFuture, SendWrapper};
use worker::Queue;

/// The name of the producer binding (`wrangler.jsonc`, rendered from OpenTofu by the deploy step).
pub const BINDING: &str = "EVENTS_QUEUE";

/// Cloudflare takes at most 100 messages in one `sendBatch`.
const BATCH_MAX: usize = 100;

/// `EventsJobs` over the `EVENTS_QUEUE` producer binding.
pub struct EventsProducer(SendWrapper<Queue>);

impl EventsProducer {
    pub fn new(queue: Queue) -> Self {
        EventsProducer(SendWrapper(queue))
    }
}

impl EventsJobs for EventsProducer {
    fn send<'a>(&'a self, messages: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(SendFuture::new(async move {
            for chunk in messages.chunks(BATCH_MAX) {
                self.0.0.send_batch(chunk.to_vec()).await.map_err(|e| QueueError(e.to_string()))?;
            }
            Ok(())
        }))
    }
}

/// After the commit that wrote the outbox rows `ids` of `school_id`: enqueue them and record it. The helper
/// the 004 handlers call; a failure is reported but is never the change's failure, because the committed rows
/// stay in the outbox and the sweep re-enqueues them.
#[allow(dead_code, reason = "the 004 handlers that write events (User Stories 1 to 4) call it after their commit")]
pub async fn after_commit(db: &Db, queue: &dyn EventsJobs, school_id: Uuid, ids: &[Uuid]) -> Result<usize, JobError> {
    app::jobs::enqueue_events(db, queue, school_id, ids, crate::runtime::now_ms()).await
}
