//! 039's two card types in the office home's «يحتاج انتباهك» list (FR-045; research R9; 027 FR-028 to
//! FR-033): the teacher-added sessions this member has not seen, as one card, and each live session needing
//! a decision (FR-024), one card each. Director and administrators only; read at every view, so a card
//! leaves as soon as the sessions are seen or the decision is taken (cancelled, held, or reassigned).


use db::extra_sessions::list::{self, Filter, Query};
use i18n::{Args, Translator};

use crate::homes::{AttentionAction, AttentionCard, AttentionProvider, AttentionProviders, Presentation};
use crate::http::BoxFuture;
use crate::render::SchoolFormat;

/// The card kinds (openapi `AttentionCard.kind`, research R13).
pub const UNSEEN: &str = "extra_sessions_unseen";
pub const NEEDS_DECISION: &str = "extra_session_needs_decision";
/// The route key the apps resolve to the list.
pub const ROUTE: &str = "extra_sessions";

pub struct Cards;

impl AttentionProvider for Cards {
    fn cards<'a, 'b>(&'a self, req: &'a db::context::Request<'b>, tr: Translator) -> BoxFuture<'a, db::Result<Vec<AttentionCard>>> {
        Box::pin(async move {
            if !req.actor.role.is_office() {
                return Ok(Vec::new());
            }
            let root = format!("/s/{}/{}/office/extra-sessions", req.actor.school.slug, req.actor.role.as_str());
            let rows = list::list_for(req, &Query::default()).await?;
            let fmt = SchoolFormat::new(&req.actor.school, tr);
            let mut cards = Vec::new();
            let unseen: Vec<&list::Row> = rows.iter().filter(|r| !r.seen && r.status != "cancelled").collect();
            if let Some(newest) = unseen.iter().map(|r| r.created_at).max() {
                let mut names: Vec<String> = Vec::new();
                for r in &unseen {
                    if !names.contains(&r.added_by_name) {
                        names.push(r.added_by_name.clone());
                    }
                }
                cards.push(AttentionCard {
                    id: UNSEEN.into(),
                    kind: UNSEEN.into(),
                    word: tr.t("extra-card-word"),
                    title: tr.t_args("extra-card-unseen-title", &Args::new().num("count", unseen.len() as i64)),
                    status: tr.t_args("extra-card-unseen-status", &Args::new().str("names", names.join("، "))),
                    action: AttentionAction {
                        label: tr.t("extra-card-unseen-action"),
                        route: ROUTE.into(),
                        id: None,
                        presentation: Presentation::Page,
                        href: format!("{root}?view={}", Filter::Unseen.as_str()),
                    },
                    urgent: false,
                    escalated: false,
                    since: newest,
                });
            }
            for r in rows.iter().filter(|r| r.needs_decision && r.open) {
                cards.push(AttentionCard {
                    id: format!("{NEEDS_DECISION}:{}", r.session_id),
                    kind: NEEDS_DECISION.into(),
                    word: tr.t("extra-card-word"),
                    title: tr.t_args("extra-card-decision-title", &Args::new().str("group", r.group_label.clone()).str("date", fmt.session_day(r.date))),
                    status: tr.t_args("extra-card-decision-status", &Args::new().str("teacher", r.teacher_name.clone().unwrap_or_default())),
                    action: AttentionAction {
                        label: tr.t("extra-card-decision-action"),
                        route: ROUTE.into(),
                        id: Some(r.session_id.to_string()),
                        presentation: Presentation::Sheet,
                        href: format!("{root}/{}", r.session_id),
                    },
                    urgent: false,
                    escalated: false,
                    since: r.created_at,
                });
            }
            Ok(cards)
        })
    }
}

/// The providers of a production build: 039's cards. A request that already carries providers (a test's
/// own layer) keeps them.
pub fn providers() -> AttentionProviders {
    // Every feature's providers (039 and 040), so this layer never hides another feature's cards.
    AttentionProviders::default()
}

/// Middleware: puts [`providers`] on a request that has none.
pub async fn layer(mut request: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    if request.extensions().get::<AttentionProviders>().is_none() {
        request.extensions_mut().insert(providers());
    }
    next.run(request).await
}
