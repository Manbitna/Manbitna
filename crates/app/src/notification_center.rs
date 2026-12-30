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
        Kind::PupilAbsence => "notification-center-pupil-absence",
    }
}

/// Who and what the entry is about: «أمينة بوزيد · 24 ديسمبر» (FR-006); empty when there is nothing to name.
pub fn subject(entry: &Entry, fmt: &crate::render::SchoolFormat) -> String {
    let s = &entry.subject;
    [s.name.clone(), s.day.map(|d| fmt.session_day(d)), s.starts.map(|t| fmt.digits(&t.format("%H:%M").to_string())), s.other.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The day the cover desk opens on: the absence's.
pub fn desk_day(entry: &Entry) -> Option<chrono::NaiveDate> {
    entry.subject.day.filter(|_| destination(entry).0 == "cover_desk")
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
        Kind::PupilAbsence => ("pupil_absences", Some(entry.target_id)),
    }
}

pub fn web_destination(actor: &Actor, entry: &Entry) -> String {
    let (screen, id) = destination(entry);
    let path = match (screen, id) {
        ("presence_request" | "behaviour_note" | "extra_session", Some(id)) => {
            return crate::web::inbox::staff_alert_path(actor, screen, id);
        }
        ("pupil_absences", Some(id)) => return crate::web::pupil_absences::path(actor, id),
        ("activity", Some(id)) => format!("office/activities/{id}"),
        ("cover_assignment", Some(id)) => format!("cover/sessions/{id}/history"),
        ("cover_desk", _) => desk_day(entry).map_or_else(|| "cover".to_string(), |day| format!("cover?date={day}")),
        ("support_access", _) => "admin/support".to_string(),
        _ => "suggestions".to_string(),
    };
    crate::school_host::school_path(&actor.school.slug, format_args!("/{}/{path}", actor.role.as_str()))
}
