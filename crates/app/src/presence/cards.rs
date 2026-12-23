//! FR-046: presence request cards in the office home's «يحتاج انتباهك» list (027 FR-028 to FR-033). No
//! card shows the reason. Request handlers only (FR-005); every read re-checks.

use chrono::Utc;
use db::presence::Summary;
use domain::Permission;
use domain::presence::State;
use i18n::Args;

use i18n::Translator;
use crate::homes::{AttentionAction, AttentionCard, AttentionProvider, Presentation};
use crate::school_host::school_path;

pub const KIND_URGENT: &str = "presence_urgent";
pub const KIND_ESCALATED: &str = "presence_escalated";
pub const KIND_FOLLOW_UP: &str = "presence_follow_up";
/// FR-058: a teacher cancelled a session. Opening it, calling the guardians or its end removes the card.
pub const KIND_SESSION_CANCELLED: &str = "session_cancelled_by_teacher";

/// The presence provider; built into [`crate::homes::AttentionProviders::collect`].
pub struct PresenceCards;

fn root(actor: &db::context::Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()))
}

fn action(tr: Translator, key: &str, route: &str, id: String, presentation: Presentation, href: String) -> AttentionAction {
    AttentionAction { label: tr.t(key), route: route.into(), id: Some(id), presentation, href }
}

/// The cards for the viewer, from the open requests (pure, so it is tested without a database).
pub fn cards_of(
    tr: Translator,
    root: &str,
    can_call: bool,
    urgent: &[Summary],
    // Each group with its label and the counts of its tracking page (FR-022: one definition).
    groups: &[(uuid::Uuid, String, crate::presence::Counts)],
    follow_ups: &[Summary],
    now: chrono::DateTime<Utc>,
) -> Vec<AttentionCard> {
    let mut cards = Vec::new();
    let mut grouped: Vec<(uuid::Uuid, Vec<&Summary>)> = Vec::new();
    for s in urgent.iter().filter(|s| s.request.state == State::Open) {
        let r = &s.request;
        if s.escalated() {
            let (key, route, presentation, href) = if can_call {
                ("presence-card-call", "presence_call", Presentation::Sheet, format!("{root}/presence/{}#call", r.id))
            } else {
                ("presence-card-replies", "presence_tracking", Presentation::Page, format!("{root}/presence/{}", r.id))
            };
            let status = if s.state == db::presence::RowState::CallMe {
                tr.t("presence-row-call-me")
            } else {
                tr.t_args(
                    "presence-card-no-answer-since",
                    &Args::new().str("duration", crate::presence::duration_label(tr, (now - r.sent_at).num_minutes())),
                )
            };
            cards.push(AttentionCard {
                id: format!("presence_request:{}", r.id),
                kind: KIND_ESCALATED.into(),
                word: tr.t("presence-card-word-escalated"),
                title: r.student_name.clone(),
                status,
                action: action(tr, key, route, r.id.to_string(), presentation, href),
                urgent: true,
                escalated: true,
                since: r.sent_at,
            });
            continue;
        }
        match r.group_id {
            Some(g) => match grouped.iter_mut().find(|(id, _)| *id == g) {
                Some((_, rows)) => rows.push(s),
                None => grouped.push((g, vec![s])),
            },
            None => cards.push(AttentionCard {
                id: format!("presence_request:{}", r.id),
                kind: KIND_URGENT.into(),
                word: tr.t("presence-card-word-urgent"),
                title: r.student_name.clone(),
                status: crate::presence::replies_label(tr, i64::from(s.answered()), 1),
                action: action(tr, "presence-card-replies", "presence_tracking", r.id.to_string(), Presentation::Page, format!("{root}/presence/{}", r.id)),
                urgent: true,
                escalated: false,
                since: r.sent_at,
            }),
        }
    }
    for (g, rows) in grouped {
        let (label, counts) = groups
            .iter()
            .find(|(id, _, _)| *id == g)
            .map(|(_, l, c)| (l.clone(), *c))
            .unwrap_or_else(|| (String::new(), crate::presence::Counts::of(&rows.iter().map(|s| (*s).clone()).collect::<Vec<_>>())));
        cards.push(AttentionCard {
            id: format!("presence_group:{g}"),
            kind: KIND_URGENT.into(),
            word: tr.t("presence-card-word-urgent"),
            title: tr.t_args("presence-card-group", &Args::new().str("group", label)),
            status: crate::presence::replies_label(tr, counts.answered, counts.total),
            action: action(tr, "presence-card-replies", "presence_group", g.to_string(), Presentation::Page, format!("{root}/presence/groups/{g}")),
            urgent: true,
            escalated: false,
            since: rows.iter().map(|s| s.request.sent_at).min().unwrap_or(now),
        });
    }
    for s in follow_ups {
        let r = &s.request;
        cards.push(AttentionCard {
            id: format!("presence_request:{}", r.id),
            kind: KIND_FOLLOW_UP.into(),
            word: tr.t("presence-card-word-follow-up"),
            title: r.student_name.clone(),
            status: tr.t_args("presence-card-reply-by", &Args::new().str("date", r.reply_by.map(|d| d.to_string()).unwrap_or_default())),
            action: action(tr, "presence-card-open", "presence_tracking", r.id.to_string(), Presentation::Page, format!("{root}/presence/{}", r.id)),
            urgent: false,
            escalated: false,
            since: r.sent_at,
        });
    }
    cards
}

/// One card per session a teacher cancelled that the direction has not opened yet (FR-058).
fn cancelled_card(
    tr: Translator,
    fmt: &crate::render::SchoolFormat,
    root: &str,
    u: &db::session_cancel::Unseen,
) -> AttentionCard {
    let reason = u
        .reason
        .map(|r| crate::session_cancel::reason_label(tr, r, u.reason_text.as_deref()))
        .unwrap_or_else(|| tr.t("ui-empty-cell"));
    AttentionCard {
        id: format!("session_cancelled:{}", u.cancellation_id),
        kind: KIND_SESSION_CANCELLED.into(),
        word: tr.t("session-cancel-card-word"),
        title: crate::session_cancel::label(tr, fmt, &u.group_label, u.date, u.start, u.end),
        status: tr.t_args(
            "session-cancel-card-status",
            &Args::new()
                .str("teacher", u.teacher_name.clone())
                .str("reason", reason),
        ),
        action: action(
            tr,
            "session-cancel-card-view",
            "session_cancellation",
            u.session_id.to_string(),
            Presentation::Page,
            format!("{root}/sessions/{}/register", u.session_id),
        ),
        urgent: domain::session_cancel::pupils_may_be_here(u.today, false, u.minutes_to_start),
        escalated: false,
        since: u.at,
    }
}

impl AttentionProvider for PresenceCards {
    fn cards<'a, 'b>(
        &'a self,
        req: &'a db::context::Request<'b>,
        tr: Translator,
    ) -> crate::http::BoxFuture<'a, db::Result<Vec<AttentionCard>>> {
        Box::pin(async move {
            if !domain::presence::is_request_handler(req.actor.role) {
                return Ok(Vec::new());
            }
            let refused = |e: db::presence::Refusal| match e {
                db::presence::Refusal::Db(e) => e,
                _ => db::Error::Data("presence cards".into()),
            };
            let urgent = db::presence::open_urgent_list(req).await.map_err(refused)?;
            let mut groups = Vec::new();
            for g in urgent.iter().filter_map(|s| s.request.group_id) {
                if !groups.iter().any(|(id, _, _)| *id == g) {
                    let view = db::presence::group(req, g).await.map_err(refused)?;
                    let counts = crate::presence::Counts::of(&view.rows);
                    groups.push((g, view.group_label, counts));
                }
            }
            let follow_ups = db::presence::follow_ups(req).await.map_err(refused)?;
            let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
            let mut cards = cards_of(
                tr,
                &root(&req.actor),
                req.actor.has_permission(Permission::ContactVisibility),
                &urgent,
                &groups,
                &follow_ups,
                Utc::now(),
            );
            for c in &mut cards {
                if c.kind == KIND_FOLLOW_UP {
                    c.status = fmt.digits(&c.status);
                }
            }
            let root = root(&req.actor);
            cards.extend(
                db::session_cancel::unseen(req)
                    .await?
                    .iter()
                    .map(|u| cancelled_card(tr, &fmt, &root, u)),
            );
            Ok(cards)
        })
    }
}
