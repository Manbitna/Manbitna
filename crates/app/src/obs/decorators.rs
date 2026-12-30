//! Send logging (feature 032 FR-005): decorators over the existing `Mailer` and `Push` ports.
//! They log the channel, the outcome and an [`ErrorClass`]; the address, token, subject and body
//! never reach them, because the entry type has no place for them.

use std::sync::Arc;

use super::{Channel, Entry, ErrorClass, Level, Logger, SendOutcome};
use crate::http::BoxFuture;
use crate::inbox::delivery::{Push, PushAlert, PushDestination};
use crate::mail::{Email, MailError, Mailer};

/// The class and outcome a failed send stands for.
pub fn classify(error: &MailError) -> (SendOutcome, ErrorClass) {
    match error {
        MailError::Transient {
            retry_after_secs: Some(_),
            ..
        } => (SendOutcome::Retry, ErrorClass::Quota),
        MailError::Transient { .. } => (SendOutcome::Retry, ErrorClass::Transport),
        MailError::Permanent(reason) if reason == crate::inbox::delivery::DESTINATION_EXPIRED => {
            (SendOutcome::Refused, ErrorClass::DestinationExpired)
        }
        MailError::Permanent(_) => (SendOutcome::Refused, ErrorClass::ProviderRefused),
    }
}

fn entry(channel: Channel, result: &Result<(), MailError>) -> Entry {
    match result {
        Ok(()) => Entry::send(channel).send_outcome(SendOutcome::Sent),
        Err(error) => {
            let (outcome, class) = classify(error);
            let level = if outcome == SendOutcome::Retry || class == ErrorClass::DestinationExpired {
                Level::Warn
            } else {
                Level::Error
            };
            Entry::send(channel)
                .level(level)
                .send_outcome(outcome)
                .class(class)
        }
    }
}

/// `Mailer` that logs each send.
pub struct LoggedMailer {
    inner: Arc<dyn Mailer>,
    log: Logger,
}

impl LoggedMailer {
    pub fn new(inner: Arc<dyn Mailer>, log: Logger) -> LoggedMailer {
        LoggedMailer { inner, log }
    }
}

impl Mailer for LoggedMailer {
    fn send<'a>(&'a self, email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let result = self.inner.send(email).await;
            self.log.emit(&entry(Channel::Email, &result));
            result
        })
    }

    fn send_for_school<'a>(&'a self, school_id: uuid::Uuid, email: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let result = self.inner.send_for_school(school_id, email).await;
            self.log.emit(&entry(Channel::Email, &result));
            result
        })
    }

    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        self.inner.is_demo()
    }
}

/// `Push` that logs each send.
pub struct LoggedPush {
    inner: Arc<dyn Push>,
    log: Logger,
}

impl LoggedPush {
    pub fn new(inner: Arc<dyn Push>, log: Logger) -> LoggedPush {
        LoggedPush { inner, log }
    }
}

impl Push for LoggedPush {
    fn send<'a>(&'a self, alert: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            let channel = match alert.destination {
                PushDestination::Fcm(_) => Channel::Fcm,
                PushDestination::Apns(_) => Channel::Apns,
                PushDestination::WebPush { .. } => Channel::WebPush,
                PushDestination::Demo { .. } => Channel::Demo,
            };
            let started = self.log.now_ms();
            let result = self.inner.send(alert).await;
            let elapsed = self.log.now_ms().saturating_sub(started);
            self.log.emit(
                &entry(channel, &result)
                    .school(alert.school_id)
                    .dispatch(alert.dispatch_id)
                    .category(alert.category)
                    .event(alert.event)
                    .role(alert.role)
                    .provider_ms(elapsed)
                    .lag_ms(alert.lag_ms),
            );
            result
        })
    }

    #[cfg(feature = "demo")]
    fn is_demo(&self) -> bool {
        self.inner.is_demo()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obs::{Environment, MemorySink};

    struct Fixed(Result<(), MailError>);

    impl Mailer for Fixed {
        fn send<'a>(&'a self, _: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
            let result = self.0.clone();
            Box::pin(async move { result })
        }
    }

    fn email() -> Email {
        Email {
            to: "marker-recipient@example.test".into(),
            subject: "marker-subject".into(),
            html: "<p>marker-body</p>".into(),
            text: "marker-body".into(),
            idempotency_key: None,
        }
    }

    async fn lines(result: Result<(), MailError>) -> Vec<String> {
        let sink = MemorySink::new();
        let log = Logger::new(Arc::new(sink.clone()), Level::Info, Environment::Dev, "abc");
        let mailer = LoggedMailer::new(Arc::new(Fixed(result)), log);
        let _ = mailer.send(&email()).await;
        sink.lines()
    }

    #[tokio::test]
    async fn a_send_logs_channel_and_outcome_and_never_the_message() {
        for result in [
            Ok(()),
            Err(MailError::Permanent(
                "marker-body refused for marker-recipient@example.test".into(),
            )),
            Err(MailError::Transient {
                retry_after_secs: Some(60),
                detail: "marker-subject".into(),
            }),
        ] {
            let lines = lines(result).await;
            assert_eq!(lines.len(), 1);
            assert!(
                lines[0].contains("\"ev\":\"send\"") && lines[0].contains("\"channel\":\"email\"")
            );
            assert!(!lines[0].contains("marker"), "{}", lines[0]);
        }
    }

    #[tokio::test]
    async fn failures_carry_a_class() {
        let refused = lines(Err(MailError::Permanent("x".into()))).await;
        assert!(
            refused[0].contains("\"class\":\"provider_refused\"")
                && refused[0].contains("\"outcome\":\"refused\"")
        );
        let slow = lines(Err(MailError::Transient {
            retry_after_secs: None,
            detail: "x".into(),
        }))
        .await;
        assert!(
            slow[0].contains("\"class\":\"transport\"")
                && slow[0].contains("\"outcome\":\"retry\"")
        );
    }
}
