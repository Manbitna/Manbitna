//! Fee schedules (006 T016; FR-003; web-routes.md): list, add and archive. A schedule targets one
//! programme or one group (data-model.md `fee_schedules.programme_id`/`fee_schedules.group_id`), with
//! its monthly amount (`fee_schedules.amount`) and day of the month it falls due (`fee_schedules.due_day`).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::tuition::{reads, writes};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{Frame, Money, base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::tuition::{self, FieldErrors};
use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::listing;
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition/schedules", get(list).post(add))
        .route("/s/{slug}/{role}/finance/tuition/schedules/{id}/archive", post(archive))
        .route("/s/{slug}/{role}/finance/tuition/schedules/print", post(print))
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name", "amount"], aliases: &[] };

#[derive(Template)]
#[template(path = "finance/schedules.html")]
#[allow(dead_code)]
struct SchedulesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    list: DataView,
    archives: Vec<(String, String, String)>,
    can_write: bool,
    action: String,
    targets: Vec<Choice>,
    form: Values,
    errors: HashMap<&'static str, String>,
    open: bool,
}

#[derive(Default)]
struct Values {
    name: String,
    amount: String,
    due_day: String,
    target: String,
}

/// The live schedules as one data view (046), with `(dialog id, archive action, name)` of the rows
/// the person may archive.
async fn schedule_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<(String, String, String)>), Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let mut found = reads::schedules(&req.tx).await.map_err(|e| auth.internal(e))?;
    let targets = reads::schedule_targets(&req.tx).await.map_err(|e| auth.internal(e))?;
    let target_name = |id: Option<Uuid>| targets.iter().find(|t| Some(t.id) == id).map(|t| t.name.clone()).unwrap_or_default();
    found.retain(|s| listing::chosen(ids, s.id));
    match state.sort.as_str() {
        "name" => found.sort_by_key(|s| arabic::normalise(&s.name)),
        "amount" => found.sort_by_key(|s| s.amount),
        _ => {}
    }
    if state.desc {
        found.reverse();
    }
    let b = base(&req.actor);
    let path = format!("{b}/schedules");
    let can_write = crate::page::may(&req.actor, Action::RecordTuition);
    let mut list = listing::empty_list(tr, "schedules", tr.t("tuition-schedules-title"), path.clone(), state, tr.t("tuition-schedules-empty"));
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "tuition-schedule-name", 30), state, &path),
        listing::column(tr, "target", "tuition-schedule-target", 24),
        listing::numeric(listing::sortable(listing::column(tr, "amount", "tuition-amount", 18), state, &path)),
        listing::column(tr, "due", "tuition-due-day-label", 18),
    ];
    list.columns[2].trail = true;
    let mut archives = Vec::new();
    for s in found {
        let target = target_name(s.group_id.or(s.programme_id));
        let due = tr.t_args("tuition-due-day", &i18n::Args::new().num("day", i64::from(s.due_day)));
        let mut items = Vec::new();
        if can_write {
            let dialog = format!("archive-{}", s.id);
            items.push(RowAction::link("calendar-days", tr.t("tuition-generate-title"), format!("{b}/generate?schedule={}", s.id)));
            items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("tuition-schedule-archive"), format!("#{dialog}")) });
            archives.push((dialog, format!("{path}/{}/archive", s.id), s.name.clone()));
        }
        list.rows.push(Row {
            id: s.id.to_string(),
            name: s.name.clone(),
            second: format!("{target} · {due}"),
            cells: vec![Cell::plain(s.name.clone()), Cell::plain(target), Cell::ltr_text(money.show(s.amount)), Cell::plain(due)],
            actions: RowActions { button: None, items },
            testid: format!("schedule-{}", s.id),
            ..Row::default()
        });
    }
    list.total = list.rows.len() as i64;
    list.counted(&SchoolFormat::new(&req.actor.school, tr));
    Ok((list, archives))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let form = Form::parse(&body);
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(&form);
    let (list, _) = schedule_list(&req, &auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "fee_schedules", "tuition-schedules-title", Vec::new(), ids.is_some());
    listing::print(req, &auth, &services, &form, table).await
}

#[allow(clippy::too_many_arguments)]
async fn respond(req: &Request<'_>, auth: &Auth, notice: Option<&str>, form: Values, errors: FieldErrors, state: &ListState, status: StatusCode) -> Result<Response, Problem> {
    let (layout, shell, mut f) = frame(req, auth, "tuition-schedules-title", "schedules", None).await?;
    let tr = f.tr;
    let targets = reads::schedule_targets(&req.tx).await.map_err(|e| auth.internal(e))?;
    let b = base(&req.actor);
    let can_write = crate::page::may(&req.actor, Action::RecordTuition);
    let (list, archives) = schedule_list(req, auth, state, None).await?;
    let list = listing::paged(list, state, &SchoolFormat::new(&req.actor.school, tr));
    if can_write {
        f.actions.insert(0, HeaderAction { href: "#new-schedule".into(), icon: "plus".into(), label: tr.t("tuition-schedule-add") });
    }
    f.notice = notice.map(|k| tr.t(k));
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let mut choices = vec![Choice::new("", tr.t("tuition-schedule-target-pick"))];
    choices.extend(targets.iter().map(|t| {
        let kind = if t.is_group { "g" } else { "p" };
        let label = tr.t(if t.is_group { "tuition-schedule-target-group" } else { "tuition-schedule-target-programme" });
        Choice::new(format!("{kind}:{}", t.id), format!("{label}: {}", t.name))
    }));
    let page = SchedulesPage {
        layout,
        tr,
        shell,
        list,
        archives,
        can_write,
        action: format!("{b}/schedules"),
        targets: choices,
        open: !errors.is_empty(),
        errors: errors.0.iter().map(|(k, v)| (*k, tr.t(v))).collect(),
        form,
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let notice = match q.get("notice").map(String::as_str) {
        Some("saved") => Some("tuition-notice-schedule-saved"),
        Some("archived") => Some("tuition-notice-schedule-archived"),
        _ => None,
    };
    let state = ListState::parse(DEF, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    respond(&req, &auth, notice, Values::default(), FieldErrors::default(), &state, StatusCode::OK).await
}

async fn add(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let values = Values { name: form.text("name"), amount: form.text("amount"), due_day: form.text("due_day"), target: form.text("target") };
    let mut errors = FieldErrors::default();
    let money = Money::of(&req.actor, crate::page::translator_for_actor(&req.actor));
    let amount = tuition::amount(&values.amount, money.minor_units, "amount", &mut errors);
    let name_len = values.name.chars().count();
    if !(1..=80).contains(&name_len) {
        errors.put("name", "tuition-error-name");
    }
    let due_day = values.due_day.parse::<i16>().ok().filter(|d| (1..=28).contains(d));
    if due_day.is_none() {
        errors.put("due_day", "tuition-error-due-day");
    }
    let target = values.target.split_once(':').and_then(|(k, id)| Some((k == "g", id.parse::<Uuid>().ok()?)));
    if target.is_none() {
        errors.put("target", "tuition-error-target");
    }
    let (Some(amount), Some(due_day), Some((is_group, target)), true) = (amount, due_day, target, errors.is_empty()) else {
        return respond(&req, &auth, None, values, errors, &ListState::parse(DEF, []), StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    let new = writes::NewSchedule {
        id: uuid_v7((config.now_ms)()),
        name: &values.name,
        amount,
        due_day,
        programme_id: (!is_group).then_some(target),
        group_id: is_group.then_some(target),
    };
    match writes::create_schedule(&req, &new).await {
        Ok(()) => {
            let to = format!("{}/schedules?notice=saved", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => match tuition::field_of(&e) {
            // A target outside the school fails the foreign key: the picker's value was not one of ours.
            Some(_) => {
                errors.put("target", "tuition-error-target");
                respond(&req, &auth, None, values, errors, &ListState::parse(DEF, []), StatusCode::UNPROCESSABLE_ENTITY).await
            }
            None => Err(auth.problem(tuition::problem(&e))),
        },
    }
}

async fn archive(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    writes::archive_schedule(&req, id).await.map_err(|e| auth.problem(tuition::problem(&e)))?;
    let to = format!("{}/schedules?notice=archived", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
