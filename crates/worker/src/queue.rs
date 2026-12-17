//! `TIMETABLE_QUEUE` on Workers (feature 003 T081; research R4, R17): the producer that implements
//! `app::jobs::TimetableJobs` (publish and the daily catch-up send through it) and the `timetable.materialise`
//! consumer.
//!
//! One message is one school and at most one 14-day window; the decisions are `app::jobs::materialise`'s (it
//! enters the database through `app.begin_job(school_id)`, reconciles the first window of the message's range,
//! advances the publication's progress and records the counts in the audit trail). This module maps them to the
//! queue's acknowledge and retry, and sends the follow-up message when a catch-up message covered more than one
//! window. Queue settings the deploy keeps in step (they live in `infra/`, not here): `max_batch_size` 1,
//! `max_concurrency` 1, retries above 3 and a dead-letter queue (`infra/modules/cloudflare/variables.tf`).
//!
//! The in-process equivalent for local development is in `crates/devserver/src/main.rs`.

use app::http::BoxFuture;
use app::jobs::{self, TimetableJobs, TimetableMessage};
use app::mail::QueueError;
use worker::send::{SendFuture, SendWrapper};
use worker::{Env, MessageBatch, MessageExt, Queue};

use crate::obs;
use crate::runtime;
use app::obs::{ErrorClass, JobOutcome};

/// The name of the binding (`wrangler.jsonc`, rendered from OpenTofu by the deploy step).
pub const BINDING: &str = "TIMETABLE_QUEUE";

/// The queue's name ends with this (`<prefix>-timetable`), which is how the one `queue` entry point tells the
/// timetable's batches from the email's.
pub const QUEUE_SUFFIX: &str = "-timetable";

/// Cloudflare takes at most 100 messages in one `sendBatch`.
const BATCH_MAX: usize = 100;

/// `TimetableJobs` over the `TIMETABLE_QUEUE` producer binding.
pub struct TimetableProducer(SendWrapper<Queue>);

impl TimetableProducer {
    pub fn new(queue: Queue) -> Self {
        TimetableProducer(SendWrapper(queue))
    }
}

impl TimetableJobs for TimetableProducer {
    fn send<'a>(
        &'a self,
        messages: &'a [TimetableMessage],
    ) -> BoxFuture<'a, Result<(), QueueError>> {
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
}

/// The consumer of a `TIMETABLE_QUEUE` batch (one message at a time, by the queue's settings).
pub async fn handle<T>(batch: MessageBatch<T>, env: Env) -> worker::Result<()> {
    let db = runtime::db(&env)?;
    let log = runtime::logger(&env);
    let producer = TimetableProducer::new(env.queue(BINDING)?);
    for message in batch.raw_iter() {
        let started = runtime::now_ms();
        let attempt = message.attempts();
        let body: TimetableMessage = match serde_wasm_bindgen::from_value(message.body()) {
            Ok(body) => body,
            Err(e) => {
                // A message nobody can read will never be readable: acknowledge it.
                let _ = e;
                obs::job(
                    &log,
                    "timetable.materialise",
                    None,
                    attempt,
                    started,
                    JobOutcome::GaveUp,
                    Some(ErrorClass::Unreadable),
                );
                message.ack();
                continue;
            }
        };
        match jobs::materialise(&db, &body, runtime::now_ms()).await {
            Ok(done) => {
                obs::job(
                    &log,
                    "timetable.materialise",
                    Some(body.school_id),
                    attempt,
                    started,
                    JobOutcome::Done,
                    None,
                );
                match done.follow_up {
                    // The rest of a long range is one more message; if it cannot be sent, retry this one (the
                    // window it did is idempotent) rather than lose the remainder.
                    Some(next) => match producer.send(std::slice::from_ref(&next)).await {
                        Ok(()) => message.ack(),
                        Err(_) => {
                            obs::job(
                                &log,
                                "timetable.follow_up",
                                Some(body.school_id),
                                attempt,
                                started,
                                JobOutcome::Retry,
                                Some(ErrorClass::Transport),
                            );
                            message.retry();
                        }
                    },
                    None => message.ack(),
                }
            }
            Err(_) => {
                obs::job(
                    &log,
                    "timetable.materialise",
                    Some(body.school_id),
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
