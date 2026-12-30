//! Demo push and notice email (005 FR-027), with no provider transport or real device token.

use std::sync::Arc;

use db::context::begin_job;
use uuid::Uuid;

use crate::http::{BoxFuture, Db, uuid_v7};
use crate::inbox::delivery::{InboxEmail, Outbound, Push, PushAlert, PushDestination, ScopedEmail};
use crate::mail::MailError;

pub const KIND_PUSH: &str = "inbox_push";
pub const KIND_EMAIL: &str = "inbox_email";

#[derive(Clone)]
struct Mailbox {
    db: Db,
    now_ms: fn() -> u64,
}

impl Mailbox {
    async fn append(
        &self,
        school: Uuid,
        dispatch: Uuid,
        kind: &str,
        recipient: &str,
        title: &str,
        body: &str,
    ) -> Result<(), MailError> {
        let unavailable = |_| MailError::Transient {
            retry_after_secs: None,
            detail: "demo mailbox unavailable".into(),
        };
        let mut conn = self.db.lease().await.map_err(unavailable)?;
        let job = begin_job(&mut conn, school, uuid_v7((self.now_ms)()))
            .await
            .map_err(unavailable)?;
        db::demo::store_inbox_message(&job.tx, dispatch, kind, recipient, title, body)
            .await
            .map_err(unavailable)?;
        job.commit().await.map_err(unavailable)?;
        Ok(())
    }
}

struct DemoPush(Mailbox);

impl Push for DemoPush {
    fn send<'a>(&'a self, alert: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let PushDestination::Demo { label } = alert.destination else {
                return Err(MailError::Permanent("real push destination in demo".into()));
            };
            let body = format!("{}\n{}", alert.prompt, alert.path);
            self.0
                .append(
                    alert.school_id,
                    alert.dispatch_id,
                    KIND_PUSH,
                    label,
                    alert.title,
                    &body,
                )
                .await
        })
    }

    fn is_demo(&self) -> bool {
        true
    }
}

struct DemoInboxEmail(Mailbox);

impl InboxEmail for DemoInboxEmail {
    fn send<'a>(&'a self, email: &'a ScopedEmail<'_>) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let msg = email.message;
            self.0
                .append(
                    email.school_id,
                    email.dispatch_id,
                    KIND_EMAIL,
                    &msg.to,
                    &msg.subject,
                    &msg.text,
                )
                .await
        })
    }

    fn is_demo(&self) -> bool {
        true
    }
}

pub(super) fn outbound(db: Db, now_ms: fn() -> u64) -> Outbound {
    let mailbox = Mailbox { db, now_ms };
    Outbound {
        releases: &crate::release::NONE,
        push: Arc::new(DemoPush(mailbox.clone())),
        email: Arc::new(DemoInboxEmail(mailbox)),
        log: None,
    }
}
