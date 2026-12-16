//! Ports that cross features (feature 002 T015; plan.md "Ports 002 calls").
//!
//! The one file for ports between features. 002 creates it; 003 adds `RegisterMarksPort` (T020) and
//! does not recreate it. A port is implemented by the feature that owns the data and is a no-op until
//! that feature exists, so 002 never reaches into a table it does not own.
//!
//! The traits use `async fn` and static dispatch, like [`crate::RelationshipProvider`]: an
//! implementation holds the request's transaction, so that what a port writes commits or rolls
//! back with the caller's own change.

use chrono::NaiveDate;
use uuid::Uuid;

/// Why a port call failed (the owning feature's database call, for example). The caller's
/// transaction is then unusable and the request answers an internal error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortError(pub String);

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "port error: {}", self.0)
    }
}

impl std::error::Error for PortError {}

/// One group enrolment of a student, as the student record's Groups tab lists it: the fields of
/// 003's `Enrolment` without the student fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrolmentSummary {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub programme_name: String,
    pub starts_on: NaiveDate,
    /// Exclusive: the first day the student is no longer in the group. `None` while open.
    pub ends_on: Option<NaiveDate>,
    pub ended_reason: Option<String>,
}

/// Group enrolments, owned by feature 003 (`group_enrolments`). **002 never writes them**:
/// withdrawal and transfer go through 003's functions behind this port.
#[allow(async_fn_in_trait)]
pub trait EnrolmentPort {
    /// The student's enrolments, history included, in the order 003 chooses.
    async fn list_for_student(&self, student_id: Uuid) -> Result<Vec<EnrolmentSummary>, PortError>;

    /// Ends the student's open enrolments in the same transaction as the withdrawal. 003 ends
    /// them at `max(effective_on, today)`, so past rosters are not rewritten.
    async fn end_enrolments_for_student(
        &self,
        student_id: Uuid,
        effective_on: NaiveDate,
        reason: &str,
    ) -> Result<(), PortError>;
}

/// A no-op enrolment port: a student has no enrolments, and ending them does nothing. The application
/// no longer uses it (`app::Enrolments` is 003's `db::groups::Enrolments`); it stays for tests of the
/// callers that need a port with nothing behind it.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoEnrolments;

impl EnrolmentPort for NoEnrolments {
    async fn list_for_student(
        &self,
        _student_id: Uuid,
    ) -> Result<Vec<EnrolmentSummary>, PortError> {
        Ok(Vec::new())
    }

    async fn end_enrolments_for_student(
        &self,
        _student_id: Uuid,
        _effective_on: NaiveDate,
        _reason: &str,
    ) -> Result<(), PortError> {
        Ok(())
    }
}

/// The register marks of a session, owned by feature 004 (`registers`). Feature 003's
/// `db::sessions::cancel` asks it before cancelling a session: a session that has register marks
/// is refused with `session_has_marks`.
///
/// 003 implements it as "always false" in `crates/db/src/sessions.rs` (`NoRegisterMarks`, the single
/// injection point) until 004 replaces that with `db::registers::has_marks`. The result carries
/// [`PortError`], like every port here, so that a database failure refuses the cancel instead of
/// reading as "no marks".
#[allow(async_fn_in_trait)]
pub trait RegisterMarksPort {
    /// Whether any register mark exists for the session.
    async fn has_marks(&self, session_id: Uuid) -> Result<bool, PortError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    #[test]
    fn no_enrolments_lists_nothing_and_ends_nothing() {
        let port = NoEnrolments;
        let student = Uuid::from_u128(1);
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(block_on(port.list_for_student(student)), Ok(Vec::new()));
        assert_eq!(
            block_on(port.end_enrolments_for_student(student, today, "withdrawn")),
            Ok(())
        );
    }
}
