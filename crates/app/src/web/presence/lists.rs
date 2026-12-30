//! The presence request lists as data views (046 T017): the office's requests and one group request.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use db::context::Request;
use db::presence::{self, Refusal, RowState, Summary};
use domain::Permission;
use domain::presence::State;
use i18n::Translator;
use uuid::Uuid;

use super::{chip_kind, root};
use crate::data_view::{Action, ListDef, Row, RowActions};
use crate::presence as words;
use crate::queue::{Item, Spec};
use crate::render::SchoolFormat;
use crate::ui::Cell;

pub(crate) const SORTS: [&str; 3] = ["order", "name", "since"];
pub(crate) const LIST: ListDef<'static> = ListDef { views: &["noanswer", "answered", "closed"], filters: &["date", "group"], aliases: &[("state", "closed", "view", "closed")] };
pub(crate) const GROUP: ListDef<'static> = ListDef { views: &["noanswer", "coming", "all"], filters: &[], aliases: &[] };

fn spec(tr: Translator, id: &'static str, base: String, title_key: &'static str, views: Vec<(&'static str, String)>, filters: Vec<(&'static str, String)>) -> Spec {
    Spec {
        id,
        base,
        title_key,
        views,
        filters,
        columns: vec![("name", tr.t("ui-col-name"), 0), ("recipients", tr.t("presence-app-recipients"), 20), ("status", tr.t("ui-col-status"), 26), ("since", tr.t("ui-col-since"), 14)],
        search_label: Some(tr.t("presence-search")),
        empty: tr.t("presence-web-empty"),
    }
}

pub(crate) fn list_spec(tr: Translator, base: String) -> Spec {
    let views = vec![("noanswer", tr.t("presence-view-no-answer")), ("answered", tr.t("presence-view-answered")), ("closed", tr.t("presence-web-past"))];
    spec(tr, "presence", base, "presence-web-list-title", views, vec![("date", tr.t("ui-col-date")), ("group", tr.t("ui-col-group"))])
}

pub(crate) fn group_spec(tr: Translator, base: String) -> Spec {
    let views = vec![("noanswer", tr.t("presence-view-no-answer")), ("coming", tr.t("presence-view-coming")), ("all", tr.t("behaviour-filter-all"))];
    spec(tr, "presence-group", base, "presence-ios-group-title", views, Vec::new())
}

/// The row of one pupil's request; the views are the caller's. `back` is the group list to return to after an
/// action of the row (FR-065), as `group_address` reads it; `None` on the list of every request.
fn item(req: &Request<'_>, tr: Translator, fmt: &SchoolFormat, s: &Summary, now: DateTime<Utc>, views: Vec<&'static str>, back: Option<&str>) -> Item {
    let v = words::row_json(tr, fmt, s, now);
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let label = v["answerLabel"].as_str().map_or_else(|| words::row_state_label(tr, s.state), str::to_string);
    let href = format!("{}/presence/{}", root(&req.actor), s.request.id);
    let remindable = s.request.state == State::Open && !s.answered() && s.state == RowState::NoAnswer;
    let anchor = format!("pupil-{}", s.request.student_id);
    let to = |path: String| match back {
        Some(back) => format!("{path}{}back={}", if path.contains('?') { '&' } else { '?' }, crate::forms::url_encode(back)),
        None => path,
    };
    let remind = remindable.then(|| Action { label: tr.t("presence-remind"), icon: "bell".into(), post: to(format!("{href}/remind")), ..Action::default() });
    let mut actions = Vec::new();
    if back.is_some() && s.request.state == State::Open {
        let call = req.actor.has_permission(Permission::ContactVisibility).then(|| {
            Action::link("phone", tr.t("presence-app-call"), to(super::call_href(&req.actor, &s.request)))
        });
        let handover = s.request.urgent.then(|| Action::link("circle-check", tr.t("presence-app-handover"), to(format!("{href}/handover"))));
        // Whoever is on the way is handed over next; the others are called.
        let coming = matches!(s.state, RowState::Coming | RowState::SomeoneElse);
        actions.extend(if coming { [handover, call] } else { [call, handover] }.into_iter().flatten());
    }
    actions.extend(remind);
    let button = (!actions.is_empty()).then(|| actions.remove(0));
    if s.state == RowState::NoGuardian {
        actions.push(Action::link("users", tr.t("presence-manage-guardians"), super::family_tab(&req.actor, s.request.student_id)));
    }
    actions.push(Action::link("user", tr.t("presence-open"), href.clone()));
    let date = s.request.sent_at.with_timezone(&super::tz(&req.actor)).date_naive();
    let (name, guardian, since) = (s.request.student_name.clone(), text("firstGuardian"), text("sinceLabel"));
    Item {
        cut: false,
        id: s.request.id,
        views,
        filters: vec![("date", date.to_string(), fmt.date(date))],
        search: format!("{name} {guardian}"),
        sort: vec![("name", name.clone()), ("since", s.request.sent_at.to_rfc3339())],
        amount: 0,
        row: Row {
            name: name.clone(),
            href,
            anchor,
            cells: vec![Cell::plain(name), Cell::plain(guardian.clone()), Cell::chip(chip_kind(s.state), label), Cell::plain(since.clone())],
            second: if guardian.is_empty() { since } else { format!("{since} · {guardian}") },
            actions: RowActions {
                button,
                items: actions,
            },
            ..Row::default()
        },
    }
}

/// Every open and past request, with the class of a group request as a filter.
pub(crate) async fn list_load(req: &Request<'_>, tr: Translator, now: DateTime<Utc>) -> Result<(Vec<Item>, Vec<Summary>), Refusal> {
    let mut rows = presence::list(req, true).await?;
    // shortcut: the reader stops at 200 open and 200 past; exactly 200 also reads as "200+".
    let open = rows.len();
    rows.extend(presence::list(req, false).await?);
    let cut = open >= 200 || rows.len() - open >= 200;
    let groups: Vec<Uuid> = rows.iter().filter_map(|s| s.request.group_id).collect();
    let classes: HashMap<Uuid, (Uuid, String)> = presence::group_classes(req, &groups).await?.into_iter().map(|(g, class, label)| (g, (class, label))).collect();
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let items = rows
        .iter()
        .map(|s| {
            let view = match (s.request.state == State::Open, s.answered()) {
                (false, _) => "closed",
                (true, true) => "answered",
                (true, false) => "noanswer",
            };
            let mut item = item(req, tr, &fmt, s, now, vec![view], None);
            // A request for one pupil belongs to no class list: any class filter leaves it out.
            let (class, label) = s.request.group_id.and_then(|g| classes.get(&g).cloned()).map_or_else(Default::default, |(id, label)| (id.to_string(), label));
            item.filters.push(("group", class, label));
            item
        })
        .collect();
    let mut items: Vec<Item> = items;
    crate::queue::mark_cut(&mut items, cut);
    Ok((items, rows))
}

/// The pupils of one group request. `back` as in [`item`].
pub(crate) fn group_items(req: &Request<'_>, tr: Translator, rows: &[Summary], now: DateTime<Utc>, back: Option<&str>) -> Vec<Item> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    rows.iter()
        .map(|s| {
            let mut views = vec!["all"];
            if s.request.state == State::Open && !s.answered() {
                views.push("noanswer");
            }
            if matches!(s.state, RowState::Coming | RowState::SomeoneElse) {
                views.push("coming");
            }
            item(req, tr, &fmt, s, now, views, back)
        })
        .collect()
}
