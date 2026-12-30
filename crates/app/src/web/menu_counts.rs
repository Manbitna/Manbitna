//! What is waiting behind each menu entry (051 FR-015, FR-016): asked for once the menu is on screen, so no page
//! waits for it. The web gets badges swapped into the menu and the tabs; `api::menu_counts` answers the same
//! figures as JSON. A figure the person may not have is absent, never zero.
//!
//! shortcut: one request per page view; keep the answer for 30 s in the browser if daily requests pass 50,000.

use axum::Router;
use std::collections::HashMap;

use axum::extract::{Extension, Query, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use db::context::Request;
use db::inbox::NoticeView;
use db::registers::{self, MyRegisterView};
use domain::Role;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::web::attendance_ui::{now_utc, school_today};
use crate::web::no_store;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    /// Unread direction alerts (office).
    pub notifications: Option<i64>,
    /// Late registers, pupils to call and sessions without a teacher (office).
    pub today: Option<db::menu::Today>,
    /// Unread behaviour notes (director).
    pub behaviour_notes: Option<i64>,
    pub announcements: i64,
    pub chat: i64,
    /// Own registers to submit (teacher).
    pub my_registers: Option<i64>,
    /// Sheets to enter, in a school with a teacher on paper (061 FR-004).
    pub sheets: Option<i64>,
}

pub async fn figures(req: &Request<'_>, config: &Config) -> Result<Figures, String> {
    let actor = &req.actor;
    let now = now_utc(config);
    let today = school_today(actor, now);
    let mut out = Figures::default();
    if actor.role.is_office() {
        out.notifications = Some(db::notification_center::badge(req).await.map_err(|e| e.to_string())?);
        out.today = Some(db::menu::today(req, today, now).await.map_err(|e| e.to_string())?);
        if actor.paper_teachers {
            out.sheets = Some(crate::paper::to_enter(req, now).await.map_err(|e| e.to_string())?);
        }
    }
    if actor.role == Role::Director {
        out.behaviour_notes = Some(actor.behaviour_unread);
    }
    let notices = db::inbox::list_notices(req, NoticeView::Received, None, None, 1).await.map_err(|e| format!("{e:?}"))?;
    out.announcements = notices.unread_count;
    out.chat = db::conversations::rooms::unread_total(req).await.map_err(|e| format!("{e:?}"))?;
    if actor.role == Role::Teacher {
        let mine = registers::list_own(&req.tx, actor.person_id, today, now).await.map_err(|e| e.to_string())?;
        out.my_registers = Some(mine.iter().filter(|i| i.view() == MyRegisterView::Todo).count() as i64);
    }
    Ok(out)
}

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/menu/counts", get(show))
}

/// `(element id, figure)`: each entry, and the tabs that make its figure up.
fn slots(f: &Figures) -> Vec<(&'static str, i64)> {
    let mut out = vec![("messages", f.announcements + f.chat), ("tab-inbox", f.announcements), ("tab-conversations", f.chat)];
    if let Some(n) = f.notifications {
        out.push(("notification-center", n));
    }
    if let Some(t) = f.today {
        out.extend([("today", t.late_registers + t.absent_to_call + t.uncovered), ("tab-late-registers", t.late_registers), ("tab-absent", t.absent_to_call), ("tab-cover", t.uncovered)]);
    }
    if let Some(n) = f.behaviour_notes {
        out.extend([("students", n), ("tab-behaviour-notes", n)]);
    }
    if let Some(n) = f.sheets {
        out.extend([("paper", n), ("tab-sheets", n)]);
    }
    if let Some(n) = f.my_registers {
        out.extend([("week", n), ("tab-registers", n)]);
    }
    out
}

/// The element ids to fill. A rail asks without `place` and gets its entries and the page's tabs; the bar
/// and «المدرسة» name their slots (`place=bar:today,bar:messages`), so nothing is sent for an element the
/// page does not have.
fn wanted(f: &Figures, tabs: &[&str], place: Option<&str>) -> Vec<(String, i64)> {
    let all = slots(f);
    let figure = |name: &str| all.iter().find(|(id, _)| *id == name).map_or(0, |(_, n)| *n);
    let tab_slots = tabs.iter().map(|t| format!("tab-{t}"));
    let ids: Vec<(String, i64)> = match place {
        Some(place) => place
            .split(',')
            .filter_map(|p| p.split_once(':'))
            .map(|(at, id)| (format!("{at}-{id}"), figure(id)))
            .chain(tab_slots.map(|id| (id.clone(), figure(&id))))
            .collect(),
        None => all
            .iter()
            .filter(|(id, _)| id.strip_prefix("tab-").is_none_or(|tab| tabs.contains(&tab)))
            .map(|(id, n)| ((*id).to_string(), *n))
            .collect(),
    };
    ids.into_iter().filter(|(_, n)| *n > 0).collect()
}

async fn show(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let tabs: Vec<&str> = query.get("tabs").map(|t| t.split(',').collect()).unwrap_or_default();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let found = figures(&req, &config).await.map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;

    let body: String = wanted(&found, &tabs, query.get("place").map(String::as_str))
        .into_iter()
        .map(|(id, n)| {
            let text = crate::ui::badge_text(u32::try_from(n).unwrap_or(u32::MAX));
            format!(
                r#"<span id="count-{id}" hx-swap-oob="true"><span class="badge" aria-hidden="true">{text}</span><span class="visually-hidden">{text} {}</span></span>"#,
                tr.t("place-waiting")
            )
        })
        .collect();
    Ok(no_store(Html(body).into_response()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_the_person_may_not_have_has_no_slot() {
        // 051 FR-016.
        let none = slots(&Figures::default());
        assert!(!none.iter().any(|(id, _)| ["today", "students", "week", "notification-center"].contains(id)));
        let office = slots(&Figures { today: Some(db::menu::Today { late_registers: 2, uncovered: 1, absent_to_call: 3 }), ..Figures::default() });
        assert!(office.contains(&("today", 6)) && office.contains(&("tab-cover", 1)));
    }

    #[test]
    fn the_bar_is_sent_only_the_slots_it_names() {
        let f = Figures { announcements: 2, chat: 1, notifications: Some(4), ..Figures::default() };
        let got = wanted(&f, &["inbox"], Some("bar:messages,bar:today"));
        assert_eq!(got, [("bar-messages".to_string(), 3), ("tab-inbox".to_string(), 2)]);
    }
}
