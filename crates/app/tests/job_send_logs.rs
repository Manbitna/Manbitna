//! Job and send log lines (feature 032 FR-005, FR-006): a materialise job, an import chunk, a failing
//! send and its retry give the right `ev=job` / `ev=send` lines, and a marker address or subject
//! never appears. No database or Workers runtime: the entries are built the way the Worker and the
//! import path build them.

use std::sync::{Arc, Mutex};

use app::http::BoxFuture;
use app::imports::{Failure, chunk_entry};
use app::mail::{Email, MailError, Mailer};
use app::obs::decorators::LoggedMailer;
use app::obs::{Entry, Environment, ErrorClass, JobOutcome, Level, Logger, MemorySink};
use serde_json::Value;
use uuid::Uuid;

const ADDRESS: &str = "marker-recipient@example.test";
const SUBJECT: &str = "marker-subject";

/// Fails with the queued results in order, then succeeds.
struct Scripted(Mutex<Vec<Result<(), MailError>>>);

impl Mailer for Scripted {
    fn send<'a>(&'a self, _: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        let next = self.0.lock().unwrap().pop().unwrap_or(Ok(()));
        Box::pin(async move { next })
    }
}

fn logger() -> (Logger, MemorySink) {
    let sink = MemorySink::new();
    let log = Logger::new(Arc::new(sink.clone()), Level::Info, Environment::Dev, "abc1234");
    (log, sink)
}

fn parse(line: &str) -> Value {
    serde_json::from_str(line).unwrap()
}

#[tokio::test]
async fn jobs_and_sends_log_fixed_fields_and_never_the_message() {
    let (log, sink) = logger();
    let school = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001);

    // The shape the Worker's queue consumer emits for a materialise job.
    log.emit(
        &Entry::job("timetable.materialise")
            .school(school)
            .attempt(2)
            .ms(7)
            .job_outcome(JobOutcome::Retry)
            .class(ErrorClass::Database),
    );
    log.emit(&chunk_entry(school, 12, None));
    log.emit(&chunk_entry(school, 3, Some(&Failure::NotFound)));

    // A failing send, then its retry that goes through.
    let mailer = LoggedMailer::new(
        Arc::new(Scripted(Mutex::new(vec![
            Ok(()),
            Err(MailError::Transient {
                retry_after_secs: None,
                detail: format!("{ADDRESS} {SUBJECT}"),
            }),
        ]))),
        log.clone(),
    );
    let email = Email {
        to: ADDRESS.into(),
        subject: SUBJECT.into(),
        html: format!("<p>{SUBJECT}</p>"),
        text: SUBJECT.into(),
        idempotency_key: None,
    };
    assert!(mailer.send(&email).await.is_err());
    assert!(mailer.send(&email).await.is_ok());

    let lines = sink.lines();
    assert_eq!(lines.len(), 5, "{lines:?}");
    let v: Vec<Value> = lines.iter().map(|l| parse(l)).collect();

    assert_eq!(v[0]["ev"], "job");
    assert_eq!(v[0]["job"], "timetable.materialise");
    assert_eq!(v[0]["attempt"], 2);
    assert_eq!(v[0]["outcome"], "retry");
    assert_eq!(v[0]["class"], "database");
    assert_eq!(v[0]["school"], school.to_string());

    assert_eq!((v[1]["ev"].as_str(), v[1]["job"].as_str()), (Some("job"), Some("import_chunk")));
    assert_eq!(v[1]["outcome"], "done");
    assert_eq!(v[1]["school"], school.to_string());
    assert_eq!(v[2]["outcome"], "failed");
    assert_eq!(v[2]["lvl"], "error");
    assert_eq!(v[2]["class"], "internal");

    assert_eq!((v[3]["ev"].as_str(), v[3]["channel"].as_str()), (Some("send"), Some("email")));
    assert_eq!(v[3]["outcome"], "retry");
    assert_eq!(v[3]["class"], "transport");
    assert_eq!(v[4]["ev"], "send");
    assert_eq!(v[4]["outcome"], "sent");

    for line in &lines {
        assert!(!line.contains("marker"), "{line}");
    }
}

#[tokio::test]
async fn push_send_skip_and_open_logs_carry_telemetry_fields_without_leaking_text() {
    use app::inbox::delivery::{DESTINATION_EXPIRED, Push, PushAlert, PushDestination};
    use app::obs::decorators::LoggedPush;

    struct ScriptedPush(Mutex<Vec<Result<(), MailError>>>);
    impl Push for ScriptedPush {
        fn send<'a>(&'a self, _: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
            let next = self.0.lock().unwrap().pop().unwrap_or(Ok(()));
            Box::pin(async move { next })
        }
    }

    let (log, sink) = logger();
    let school = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0002);
    let dispatch = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0003);
    let push = LoggedPush::new(
        Arc::new(ScriptedPush(Mutex::new(vec![
            Err(MailError::Permanent(DESTINATION_EXPIRED.into())),
            Ok(()),
        ]))),
        log.clone(),
    );
    let alert = PushAlert {
        school_id: school,
        dispatch_id: dispatch,
        ttl_seconds: 300,
        destination: PushDestination::Fcm("marker-fcm-token"),
        title: "marker-school-name",
        prompt: "marker-private-prompt",
        path: "/inbox/open/marker-locator",
        category: "urgent_presence_requests",
        event: Some("urgent_request_sent"),
        role: "guardian",
        lag_ms: 1250,
    };
    assert!(push.send(&alert).await.is_ok());
    assert!(push.send(&alert).await.is_err());

    let lines = sink.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let ok = parse(&lines[0]);
    assert_eq!(ok["ev"], "send");
    assert_eq!(ok["channel"], "fcm");
    assert_eq!(ok["outcome"], "sent");
    assert_eq!(ok["category"], "urgent_presence_requests");
    assert_eq!(ok["event"], "urgent_request_sent");
    assert_eq!(ok["role"], "guardian");
    assert_eq!(ok["dispatch_id"], dispatch.to_string());
    assert_eq!(ok["lag_ms"], 1250);
    assert!(ok["provider_ms"].is_u64());

    let expired = parse(&lines[1]);
    assert_eq!(expired["lvl"], "warn");
    assert_eq!(expired["outcome"], "refused");
    assert_eq!(expired["class"], "destination_expired");

    for line in &lines {
        assert!(!line.contains("marker"), "{line}");
    }
}
