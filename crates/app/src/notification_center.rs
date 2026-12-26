//! Shared notification-center presentation and typed destinations (041).
use db::{context::Actor, notification_center::{Entry, Filter, Kind}};
use uuid::Uuid;

pub const FILTERS: [Filter; 3] = [Filter::All, Filter::Unread, Filter::FollowUp];

pub fn base(actor: &Actor) -> String {
    crate::school_host::school_path(&actor.school.slug, format_args!("/{}/notifications", actor.role.as_str()))
}

pub fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::PresenceEscalation => "notification-center-presence",
        Kind::CoverWork => "notification-center-cover",
        Kind::BehaviourNote => "notification-center-behaviour",
        Kind::Suggestion => "notification-center-suggestion",
        Kind::ExtraSession => "notification-center-extra-session",
        Kind::ActivityReply => "notification-center-activity",
        Kind::OperatorAccess => "notification-center-operator-access",
    }
}

pub fn label(filter: Filter) -> &'static str {
    match filter {
        Filter::All => "notification-center-all",
        Filter::Unread => "notification-center-unread",
        Filter::FollowUp => "notification-center-follow-up",
    }
}

pub fn cursor(filter: Filter, id: Uuid) -> String {
    format!("{}.{id}", filter.code())
}

pub fn parse_cursor(filter: Filter, value: &str) -> Option<Uuid> {
    let (scope, id) = value.split_once('.')?;
    (filter.code() == scope).then_some(())?;
    id.parse().ok()
}

pub fn destination(entry: &Entry) -> (&'static str, Option<Uuid>) {
    match entry.kind {
        Kind::PresenceEscalation => ("presence_request", Some(entry.target_id)),
        Kind::CoverWork => entry.cover_session_id.map_or(
            ("cover_desk", None), |id| ("cover_assignment", Some(id)),
        ),
        Kind::BehaviourNote => ("behaviour_note", Some(entry.target_id)),
        Kind::Suggestion => ("suggestion_review", None),
        Kind::ExtraSession => ("extra_session", Some(entry.target_id)),
        Kind::ActivityReply => ("activity", Some(entry.target_id)),
        Kind::OperatorAccess => ("support_access", None),
    }
}

pub fn web_destination(actor: &Actor, entry: &Entry) -> String {
    let (screen, id) = destination(entry);
    let path = match (screen, id) {
        ("presence_request" | "behaviour_note" | "extra_session", Some(id)) => {
            return crate::web::inbox::staff_alert_path(actor, screen, id);
        }
        ("activity", Some(id)) => format!("office/activities/{id}"),
        ("cover_assignment", Some(id)) => format!("cover/sessions/{id}/history"),
        ("cover_desk", _) => "cover".to_string(),
        ("support_access", _) => "admin/support".to_string(),
        _ => "suggestions".to_string(),
    };
    crate::school_host::school_path(&actor.school.slug, format_args!("/{}/{path}", actor.role.as_str()))
}
