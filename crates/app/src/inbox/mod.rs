//! Shared request and display rules for the inbox web and JSON routes.

pub mod attendance;
pub mod delivery;
pub mod message;
// 039 exceptional session
pub mod extra_sessions;
pub mod session_cancel;

use db::inbox::{Notice, Refusal};
use i18n::Translator;

use crate::auth::Auth;
use crate::http::{Problem, ProblemCode};

pub fn problem(auth: &Auth, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::Missing => auth.problem(ProblemCode::NotFound),
        Refusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        Refusal::Invalid | Refusal::GroupUnavailable => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Revision => auth.problem(ProblemCode::InboxRevisionConflict),
        Refusal::AudienceChanged => auth.problem(ProblemCode::InboxAudienceChanged),
        Refusal::KeyReused => auth.problem(ProblemCode::InboxKeyReused),
        Refusal::AcknowledgementUnavailable => {
            auth.problem(ProblemCode::InboxAcknowledgementUnavailable)
        }
        Refusal::PupilsUnconfirmed => auth.problem(ProblemCode::InboxPupilsUnconfirmed),
        Refusal::Db(error) => auth.internal(error),
    }
}

pub fn attribution(notice: &Notice, tr: Translator) -> String {
    if notice.attribution_kind == "office" {
        tr.t("inbox-office")
    } else {
        notice.attribution_label.clone()
    }
}
