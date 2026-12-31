//! What a failed job may log (feature 032 FR-005, FR-006, FR-025), and how a job with nothing to do ends.

use app::jobs::JobError;
use app::obs::ErrorClass;

#[test]
fn a_failure_names_its_step_class_and_sqlstate() {
    let refused = JobError("database: Protocol Error (58000)".into()).at("session_change");
    let (step, class, code) = refused.evidence();
    assert_eq!((step, class), (Some("session_change"), ErrorClass::Database));
    assert_eq!(code.unwrap().as_str(), "58000");

    let (step, class, code) = JobError("database: connection closed".into()).at("inbox").evidence();
    assert_eq!((step, class, code), (Some("inbox"), ErrorClass::Database, None));

    let (step, class, code) = JobError("queue full (ABCDE)".into()).evidence();
    assert_eq!((step, class, code), (None, ErrorClass::Internal, None));
}

/// A dropped job sends `ROLLBACK` without waiting, and the projector opens the next transaction on the same
/// connection at once. Local Postgres accepts that, so only the source can be checked here.
#[test]
fn a_projection_with_nothing_to_do_awaits_its_rollback() {
    for (name, source) in [
        ("extra_sessions", include_str!("../src/inbox/extra_sessions.rs")),
        ("session_cancel", include_str!("../src/inbox/session_cancel.rs")),
        ("session_change", include_str!("../src/inbox/session_change.rs")),
    ] {
        let exits: Vec<_> = source.match_indices("return Ok(Vec::new());").collect();
        assert!(!exits.is_empty(), "{name}: early return not found");
        for (at, _) in exits {
            assert!(source[..at].trim_end().ends_with("job.rollback().await?;"), "{name}: returns with its transaction open");
        }
    }
}
