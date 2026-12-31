//! Shared request and display rules for the inbox web and JSON routes.

pub mod attendance;
pub mod delivery;
pub mod message;
// 039 exceptional session
pub mod extra_sessions;
pub mod lesson_alert;
pub mod session_cancel;
pub mod session_change;

use db::inbox::{Notice, Refusal, ThreadSummary};
use i18n::{Args, Translator};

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
        Refusal::NoRecipients => auth.problem(ProblemCode::InboxNoRecipients),
        Refusal::Db(error) => auth.internal(error),
    }
}

/// 054 FR-017: the title of a private thread for its reader (who it is with) and its second line (what
/// kind, about which notice and child). A thread offered for hand-over names nobody.
pub fn thread_lines(t: &ThreadSummary, tr: Translator) -> (String, String) {
    let child = |key: &str| t.child.as_ref().filter(|_| t.guardian).map(|c| tr.t_args(key, &Args::new().str("child", c.clone())));
    let title = match (&t.counterpart, t.own) {
        _ if t.kind.is_empty() && t.label.is_empty() => tr.t("inbox-office-enquiry"),
        (Some(name), true) => name.clone(),
        (None, true) => tr.t("inbox-office"),
        (_, false) => child("inbox-thread-guardian-of").map_or_else(|| t.label.clone(), |of| format!("{of} · {}", t.label)),
    };
    let kind = (!t.kind.is_empty()).then(|| tr.t(&format!("inbox-thread-kind-{}", t.kind)));
    let about = child("inbox-thread-about").filter(|_| t.own);
    let detail = [kind, t.title.clone().or_else(|| t.subject.clone()), about].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    (title, detail)
}

pub fn attribution(notice: &Notice, tr: Translator) -> String {
    if notice.attribution_kind == "office" {
        tr.t("inbox-office")
    } else {
        notice.attribution_label.clone()
    }
}
