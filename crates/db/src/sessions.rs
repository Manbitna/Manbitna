//! Sessions: cancel and reinstate, and the injection point of the register-marks check (feature
//! 003, data-model.md `Session`).
//!
//! `cancel` and `reinstate` are added by the changes story (they are the only code paths that set or
//! clear `status = 'cancelled'`). What exists now is [`NoRegisterMarks`], the always-false stub of
//! `domain::ports::RegisterMarksPort`. It is the single place that decides, until feature 004
//! replaces it with `db::registers::has_marks`: `cancel` takes the port as a parameter, so 004 swaps
//! the implementation here and nowhere else.

use domain::ports::{PortError, RegisterMarksPort};
use uuid::Uuid;

/// The register-marks port until feature 004 exists: no session has marks, so nothing is refused
/// with `session_has_marks`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRegisterMarks;

impl RegisterMarksPort for NoRegisterMarks {
    async fn has_marks(&self, _session_id: Uuid) -> Result<bool, PortError> {
        Ok(false)
    }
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
    fn the_stub_says_no_session_has_marks() {
        let port = NoRegisterMarks;
        for n in [0u128, 1, u128::MAX] {
            assert_eq!(block_on(port.has_marks(Uuid::from_u128(n))), Ok(false));
        }
    }
}
