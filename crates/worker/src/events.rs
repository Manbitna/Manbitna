//! `EVENTS_QUEUE` on Workers: the attendance producer and school inbox worker.
//!
//! 004 writes its events to the outbox in the same transaction as the change; after the commit a handler
//! calls [`after_commit`], which puts `{school_id, outbox_ids[<= 25]}` on the queue and records the time on
//! the rows (`app::jobs::enqueue_events`). The every-tick job `outbox_sweep` (`schedule.rs`) re-enqueues what
//! was never processed. The school inbox consumer handles the tagged 005 jobs. A queue with no consumer keeps its messages, and the sweep's cap of six attempts per row bounds
//! what that costs.
//!
//! The queue is declared in `infra/modules/cloudflare` (with its dead-letter queue) and rendered into
//! `wrangler.jsonc` as the producer binding [`BINDING`] by `tools/deploy/render-wrangler.sh`; the in-process
//! equivalent of local development is in `crates/devserver/src/main.rs`.

use app::http::{BoxFuture, Db};
use app::inbox::delivery::{self, Work};
use app::jobs::Uuid;
use app::jobs::{EventsJobs, EventsMessage, JobError};
use app::mail::QueueError;
use app::obs::{ErrorClass, JobOutcome};
use worker::send::{SendFuture, SendWrapper};
use worker::{Env, MessageBatch, MessageExt, Queue};

/// The name of the producer binding (`wrangler.jsonc`, rendered from OpenTofu by the deploy step).
pub const BINDING: &str = "EVENTS_QUEUE";
pub const QUEUE_SUFFIX: &str = "-events";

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
                app::obs::subrequest();
                self.0
                    .0
                    .send_batch(chunk.to_vec())
                    .await
                    .map_err(|e| QueueError(e.to_string()))?;
            }
            Ok(())
        }))
    }
    fn send_inbox<'a>(&'a self, work: &'a [Work]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(SendFuture::new(async move {
            for chunk in work.chunks(BATCH_MAX) {
                app::obs::subrequest();
                self.0
                    .0
                    .send_batch(chunk.to_vec())
                    .await
                    .map_err(|_| QueueError("inbox queue unavailable".into()))?;
            }
            Ok(())
        }))
    }
    /// 038 R6: the escalation checks, each delivered after the school's delay.
    fn send_inbox_delayed<'a>(&'a self, work: &'a [Work], delay_secs: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(SendFuture::new(async move {
            for item in work {
                app::obs::subrequest();
                self.0
                    .0
                    .send(worker::MessageBuilder::new(item).delay_seconds(delay_secs).build())
                    .await
                    .map_err(|_| QueueError("inbox queue unavailable".into()))?;
            }
            Ok(())
        }))
    }
}

/// After the commit that wrote the outbox rows `ids` of `school_id`: enqueue them and record it. The helper
/// the 004 handlers call; a failure is reported but is never the change's failure, because the committed rows
/// stay in the outbox and the sweep re-enqueues them.
#[allow(
    dead_code,
    reason = "the 004 handlers that write events (User Stories 1 to 4) call it after their commit"
)]
pub async fn after_commit(
    db: &Db,
    queue: &dyn EventsJobs,
    school_id: Uuid,
    ids: &[Uuid],
) -> Result<usize, JobError> {
    app::jobs::enqueue_events(db, queue, school_id, ids, crate::runtime::now_ms()).await
}

/// Queues the work a projection asked for; a failure of either is the message's failure.
async fn send_next(producer: &EventsProducer, result: Result<Vec<Work>, JobError>) -> Result<(), JobError> {
    producer.send_inbox(&result?).await.map_err(|e| JobError(e.to_string()).at("events_queue"))
}

pub async fn handle<T>(batch: MessageBatch<T>, env: Env) -> worker::Result<()> {
    let db = crate::runtime::db(&env)?;
    let settings = crate::runtime::settings(&env)?;
    let outbound = crate::runtime::inbox_outbound(&env)?;
    let producer = EventsProducer::new(env.queue(BINDING)?);
    let log = crate::runtime::logger(&env);
    for message in batch.raw_iter() {
        let started = crate::runtime::now_ms();
        let attempt = message.attempts();
        let work: Work = match serde_wasm_bindgen::from_value(message.body()) {
            Ok(work) => work,
            Err(_) => {
                match serde_wasm_bindgen::from_value::<EventsMessage>(message.body()) {
                    // Feature 004's events become inbox notices (005 FR-028).
                    Ok(events) => match app::inbox::attendance::project(
                        &db,
                        &events,
                        crate::runtime::now_ms(),
                    )
                    .await
                    {
                        Ok(next) if next.is_empty() => message.ack(),
                        result => match send_next(&producer, result).await {
                            Ok(()) => message.ack(),
                            Err(e) => {
                                crate::obs::job_failed(
                                    &log,
                                    "events.attendance_projection",
                                    Some(events.school_id),
                                    attempt,
                                    started,
                                    JobOutcome::Retry,
                                    &e,
                                );
                                message.retry();
                            }
                        },
                    },
                    Err(_) => {
                        crate::obs::job(
                            &log,
                            "events.unreadable",
                            None,
                            attempt,
                            started,
                            JobOutcome::GaveUp,
                            Some(ErrorClass::Unreadable),
                        );
                        message.ack();
                    }
                }
                continue;
            }
        };
        #[cfg(not(feature = "demo"))]
        if let Work::VoiceExpiry { school_id, lesson_id } = work {
            match crate::runtime::realtimekit(&env) {
                Some(provider) if crate::voice_lessons::expire(&db, &provider, school_id, lesson_id, crate::runtime::now_ms()).await.is_ok() => message.ack(),
                _ => message.retry(),
            }
            continue;
        }
        match delivery::process(&db, &outbound, &settings, work, crate::runtime::now_ms()).await {
            Ok(next) if next.is_empty() => message.ack(),
            Ok(next) if producer.send_inbox(&next).await.is_ok() => message.ack(),
            _ => {
                crate::obs::job(
                    &log,
                    "events.inbox",
                    None,
                    attempt,
                    started,
                    JobOutcome::Retry,
                    Some(ErrorClass::Database),
                );
                message.retry();
            }
        }
    }
    Ok(())
}
