//! The demo mailer (feature 010 T039; research R6, FR-012, SC-005): nothing a demo build would send
//! leaves the process. Each message is stored in the copy's demo mailbox (`app.demo_store_message`),
//! where the visitor reads what the school would have sent.
//!
//! - As the invitations' [`EmailQueue`], [`DemoMailer`] renders the invitation exactly as the product
//!   would (the school's identity, the link) and stores it for the invitation's school. There is no
//!   queue, no quota and no provider, so a demo deployment has neither the email queue binding nor an
//!   email secret.
//! - The bare [`Mailer`] is used by sign-in codes. Demo closes those endpoints. Feature 005
//!   uses the school-aware inbox ports returned by [`outbound`], which save their dispatches.
//!
//! [`outbound`] is the one place a demo build chooses its senders; the devserver, the Worker and the
//! tests all use it, and `Services::outbound` lists every sender a test must find to be a demo one.

use std::sync::Arc;

use db::context::{begin_invitation_job, begin_job};

use crate::http::{BoxFuture, Db, uuid_v7};
use crate::mail::{
    Email, EmailQueue, InvitationSender, MailError, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};

/// The message kind of an invitation (`demo_mailbox.kind`).
pub const KIND_INVITATION: &str = "invitation";

/// Stores what the school would have sent, in the mailbox of the school it concerns.
#[derive(Clone)]
pub struct DemoMailer {
    db: Db,
    now_ms: fn() -> u64,
}

impl DemoMailer {
    /// `db` is a handle of its own: a request holds its connection while it queues an invitation.
    pub fn new(db: Db, now_ms: fn() -> u64) -> DemoMailer {
        DemoMailer { db, now_ms }
    }

    /// Files `email` in the mailbox of `school_id`, in one system transaction of that school.
    pub async fn store(
        &self,
        school_id: uuid::Uuid,
        kind: &str,
        email: &Email,
    ) -> Result<(), QueueError> {
        let fail = |e: db::Error| QueueError(format!("demo mailbox: {e}"));
        let mut conn = self.db.lease().await.map_err(fail)?;
        let job = begin_job(&mut conn, school_id, uuid_v7((self.now_ms)()))
            .await
            .map_err(fail)?;
        db::demo::store_message(&job.tx, kind, &email.to, &email.subject, &email.text)
            .await
            .map_err(fail)?;
        job.commit().await.map_err(fail)?;
        Ok(())
    }
}

impl EmailQueue for DemoMailer {
    fn enqueue<'a>(
        &'a self,
        message: &'a QueuedInvitation,
        _delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(
                &message.to,
                &message.content,
                Some(message.invitation_id.to_string()),
            )
            .map_err(|e| QueueError(e.to_string()))?;
            let fail = |e: db::Error| QueueError(format!("demo mailbox: {e}"));
            let mut conn = self.db.lease().await.map_err(fail)?;
            let job = begin_invitation_job(
                &mut conn,
                message.school_id,
                message.invitation_id,
                uuid_v7((self.now_ms)()),
            )
            .await
            .map_err(fail)?;
            db::demo::store_message(
                &job.tx,
                KIND_INVITATION,
                &email.to,
                &email.subject,
                &email.text,
            )
            .await
            .map_err(fail)?;
            job.commit().await.map_err(fail)?;
            Ok(())
        })
    }

    fn is_demo(&self) -> bool {
        true
    }
}

impl Mailer for DemoMailer {
    fn send<'a>(&'a self, _email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        // No school in a bare email: nothing to file, and nothing is sent (see the module note).
        Box::pin(async { Ok(()) })
    }

    fn is_demo(&self) -> bool {
        true
    }
}

/// The senders of a demo build: the demo mailer as the port and as the invitations' queue.
pub fn outbound(
    db: Db,
    now_ms: fn() -> u64,
) -> (
    Arc<dyn Mailer>,
    InvitationSender,
    crate::inbox::delivery::Outbound,
) {
    let inbox = super::inbox_delivery::outbound(db.clone(), now_ms);
    let mailer = DemoMailer::new(db, now_ms);
    (
        Arc::new(mailer.clone()),
        InvitationSender::new(Arc::new(mailer), Quota::default()),
        inbox,
    )
}
