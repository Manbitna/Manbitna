//! The office's today (feature 003 US6 T114, T115; contracts/web-routes.md "Today"; FR-020): the groups that meet
//! today in time order with room and teacher, the banner of a holiday or a closure, and the sessions that need a
//! teacher, each linking to its change dialog. The director's `todays_groups` and the administrator's `timetable`
//! home sections embed the same data ([`home_section`]). Office only.

use crate::data_view::{DataView, Fragment, ListDef, ListState};
use crate::forms::Form;
use crate::queue::{self, Item};
use crate::web::office::session_list;
use askama::Template;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::timetable::reads::SessionView;
use domain::Action;
use domain::calendar::parse_date;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::schedule::{self, Today};
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::school_host::school_path;
use crate::web::office::sessions::begin;
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/office/today", get(today_page))
        .route(
            "/s/{slug}/{role}/office/today/print",
            axum::routing::post(print),
        )
}

#[derive(Template)]
#[template(path = "office/today.html")]
struct TodayPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    recent_href: String,
    ops_tabs: Vec<Tab>,
    date_label: String,
    banner: Option<String>,
    list: DataView,
}

const SORTS: [&str; 3] = ["time", "group", "teacher"];
pub(crate) const DEF: ListDef<'static> = ListDef {
    views: &["all", "late", "noteacher", "cancelled"],
    filters: &["date", "teacher", "room"],
    sorts: &SORTS,
    aliases: &[],
};

/// The sessions of the day the state names (today without one) as list items, and the holiday banner.
pub(crate) async fn items(
    req: &Request<'_>,
    config: &Config,
    tr: Translator,
    state: &ListState,
) -> db::Result<(
    chrono::NaiveDate,
    Option<String>,
    Vec<Item>,
    Vec<SessionView>,
)> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let local = db::timetable::today(req).await?;
    let date = parse_date(state.filter("date")).ok().unwrap_or(local);
    let now = crate::web::attendance_ui::now_utc(config);
    let views = db::timetable::reads::office_today(&req.tx, date).await?;
    let registers = schedule::RegisterIndex::new(
        &db::registers::day_states(&req.tx, date, date.succ_opt().unwrap_or(date), now).await?,
    );
    let replies = crate::web::presence::today(req, tr, date)
        .await?
        .map(|p| p.by_session)
        .unwrap_or_default();
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let here = state.href(&format!("{root}/office/today"));
    let links = session_list::Links {
        root: &root,
        here: &here,
    };
    let now_local = fmt.local(now);
    let mut sessions: Vec<_> = views.iter().filter(|v| !v.is_holiday()).collect();
    sessions.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| a.group_label.cmp(&b.group_label))
    });
    let items = sessions
        .iter()
        .map(|v| {
            session_list::item(
                v,
                tr,
                &fmt,
                &links,
                registers.of(v),
                now_local,
                replies.get(&v.id),
            )
        })
        .collect();
    let banner = schedule::today_of(&views)
        .closure
        .map(|(kind, label)| schedule::holiday_banner(tr, &kind, &label));
    Ok((date, banner, items, views))
}

/// The one query of the office's day: every session of the date.
pub async fn load(req: &Request<'_>, date: chrono::NaiveDate) -> db::Result<Today> {
    let views = db::timetable::reads::office_today(&req.tx, date).await?;
    Ok(schedule::today_of(&views))
}

async fn today_page(
    auth: Auth,
    headers: HeaderMap,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (date, banner, items, _) = items(&req, &config, tr, &state).await.map_err(internal)?;
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let list = queue::data_view(
        tr,
        &fmt,
        &state,
        &session_list::today_spec(tr, format!("{root}/office/today")),
        &SORTS,
        &items,
    );
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(
            StatusCode::OK,
            &Fragment { v: list },
            &headers,
        )?));
    }
    let title = tr.t("today-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let scanner = super::scan::entrance_action(actor, tr);
    let page = TodayPage {
        layout,
        tr,
        shell,
        title,
        recent_href: if scanner.is_some() {
            format!("{}/recent", super::scan::entrance_href(actor))
        } else {
            String::new()
        },
        // The entrance scanner (027 US3, FR-014) comes first, then the search for another day.
        actions: scanner
            .into_iter()
            .chain([HeaderAction { icon: "search".into(), label: tr.t("today-search-other-day"), href: format!("{root}/office/sessions") }])
            .collect(),
        back_href: String::new(),
        ops_tabs: super::daily_ops_tabs(actor, tr, "today"),
        date_label: fmt.date(date),
        banner,
        list,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    print_list(auth, &config, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(
    auth: Auth,
    config: &Config,
    db: &Db,
    services: &crate::services::Services,
    form: &Form,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(DEF, form.pairs());
    let (_, _, items, _) = items(&req, config, tr, &state)
        .await
        .map_err(|e| auth.internal(e))?;
    queue::print(
        req,
        &auth,
        services,
        form,
        &state,
        &session_list::today_spec(tr, String::new()),
        &items,
    )
    .await
}
