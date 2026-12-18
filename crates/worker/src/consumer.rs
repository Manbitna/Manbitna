//! The `EMAIL_QUEUE` consumer: sends queued invitation emails within the daily quota
//! (research R5). The decisions are `app::jobs::deliver_invitation`'s; this module maps them to the
//! queue's acknowledge and retry.
//!
//! Queue settings the deploy should keep in step (they live in `infra/`, not here): a small
//! `max_batch_size` (a message costs a database transaction and an HTTP call, and a free-plan
//! invocation has 50 subrequests), `max_concurrency` of 1 (the day's count is read and written
//! without a lock), and a `max_retries` above the default 3 plus a dead-letter queue: a held
//! invitation is redelivered once per quota day.

use app::jobs::{self, Delivery};
use app::mail::{QueuedInvitation, Quota};
use worker::{Env, MessageBatch, MessageExt, QueueRetryOptionsBuilder, RawMessage};

use crate::obs;
use crate::runtime;
use app::obs::{ErrorClass, JobOutcome};

fn retry_in(message: &RawMessage, secs: u32) {
    message.retry_with_options(
        &QueueRetryOptionsBuilder::new()
            .with_delay_seconds(secs)
            .build(),
    );
}

pub async fn handle(batch: MessageBatch<QueuedInvitation>, env: Env) -> worker::Result<()> {
    let db = runtime::db(&env)?;
    let log = runtime::logger(&env);
    let mailer: std::sync::Arc<dyn app::mail::Mailer> = std::sync::Arc::new(
        app::obs::decorators::LoggedMailer::new(runtime::mailer(&env)?, log.clone()),
    );
    let quota = Quota::default();

    for message in batch.raw_iter() {
        let started = runtime::now_ms();
        let attempt = message.attempts();
        let body: QueuedInvitation = match serde_wasm_bindgen::from_value(message.body()) {
            Ok(body) => body,
            Err(_) => {
                // A message nobody can read will never be readable: acknowledge it.
                obs::job(
                    &log,
                    "email.invitation",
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
        match jobs::deliver_invitation(&db, &*mailer, &quota, &body, runtime::now_ms()).await {
            Ok(Delivery::Sent | Delivery::NoLongerNeeded) => {
                obs::job(
                    &log,
                    "email.invitation",
                    Some(body.school_id),
                    attempt,
                    started,
                    JobOutcome::Done,
                    None,
                );
                message.ack();
            }
            Ok(Delivery::Wait { retry_in_secs } | Delivery::Hold { retry_in_secs }) => {
                obs::job(
                    &log,
                    "email.invitation",
                    Some(body.school_id),
                    attempt,
                    started,
                    JobOutcome::Retry,
                    Some(ErrorClass::Quota),
                );
                retry_in(&message, retry_in_secs);
            }
            Ok(Delivery::Retry { retry_in_secs }) => {
                obs::job(
                    &log,
                    "email.invitation",
                    Some(body.school_id),
                    attempt,
                    started,
                    JobOutcome::Retry,
                    Some(ErrorClass::Transport),
                );
                match retry_in_secs {
                    Some(secs) => retry_in(&message, secs),
                    None => message.retry(),
                }
            }
            Ok(Delivery::Failed(_)) => {
                obs::job(
                    &log,
                    "email.invitation",
                    Some(body.school_id),
                    attempt,
                    started,
                    JobOutcome::Failed,
                    Some(ErrorClass::ProviderRefused),
                );
                message.ack();
            }
            Err(_) => {
                obs::job(
                    &log,
                    "email.invitation",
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
