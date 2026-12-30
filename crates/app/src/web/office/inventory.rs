//! The school inventory (feature 021): `…/office/inventory` lists the items with filters and an add
//! sheet; `…/office/inventory/{id}` changes, moves, retires or restores one and shows its history.
//! Director and administrator only (`Action::ManageInventory`, checked on every request). Forms work
//! without JavaScript; the retire and restore dialogs ask for a reason.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::inventory::{self, Filter, Item, ItemInput, Many, Refusal, RoomOption};
use domain::Action;
use domain::inventory as rules;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as DvAction, Bulk, DataView, ListDef, ListState, Row, RowActions};
use crate::services::Services;
use crate::web::listing;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, HeaderAction};
use crate::ui_forms::Choice;
use crate::web::admin::audit::{action_text, change_lines};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render, see_other};

pub(crate) const PAGE: i64 = 50;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/office/inventory";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/print"), post(print))
        .route(&format!("{base}/bulk/{{change}}"), post(bulk))
        .route(&format!("{base}/{{id}}"), get(detail).post(update))
        .route(&format!("{base}/{{id}}/history/print"), post(print_history))
        .route(&format!("{base}/{{id}}/retire"), post(retire))
        .route(&format!("{base}/{{id}}/restore"), post(restore))
}

fn base(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office/inventory", actor.role.as_str()))
}

/// What a form shows back, and the message next to each refused field.
#[derive(Default)]
struct Values {
    number: String,
    quantity: String,
    kind: String,
    room: String,
    needs_repair: bool,
    note: String,
}

impl Values {
    fn of(form: &Form) -> Values {
        Values {
            number: form.text("number"),
            quantity: form.text("quantity"),
            kind: form.text("type"),
            room: form.text("room"),
            needs_repair: form.text("condition") == "repair",
            note: form.text("note"),
        }
    }

    fn condition(&self) -> &'static str {
        if self.needs_repair { "repair" } else { "good" }
    }

    /// The checked input, or the translation key of each refused field.
    fn check(&self) -> Result<(Option<i32>, ItemInput), Errors> {
        let mut errors = Errors::new();
        let number = rules::number(&self.number).map_err(|k| errors.insert("number", k)).ok();
        let kind = rules::kind(&self.kind).map_err(|k| errors.insert("type", k)).ok();
        let note = rules::note(&self.note).map_err(|k| errors.insert("note", k)).ok();
        let room_id = match self.room.as_str() {
            "" => Some(None),
            id => id.parse().ok().map(Some),
        };
        if room_id.is_none() {
            errors.insert("room", "inventory-error-room");
        }
        match (number, kind, note, room_id) {
            (Some(number), Some(kind), Some(note), Some(room_id)) if errors.is_empty() => {
                Ok((number, ItemInput { kind, room_id, needs_repair: self.needs_repair, note }))
            }
            _ => Err(errors),
        }
    }
}

type Errors = BTreeMap<&'static str, &'static str>;

/// The field a refusal belongs to, or the problem page it is.
fn refused(auth: &Auth, refusal: Refusal) -> Result<Errors, Problem> {
    let (field, key) = match refusal {
        Refusal::NumberTaken => ("number", "inventory-error-taken"),
        Refusal::NumberOutOfRange => ("number", "inventory-error-number"),
        Refusal::Room => ("room", "inventory-error-room"),
        Refusal::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refusal::Retired => return Err(auth.problem(ProblemCode::Forbidden)),
        Refusal::Db(e) => return Err(auth.internal(e)),
    };
    Ok(Errors::from([(field, key)]))
}

/// A message with its limits as arguments, so the numbers follow the school's digits.
pub(crate) fn limited(tr: Translator, key: &str) -> String {
    let max = match key {
        "inventory-error-quantity" | "inventory-quantity-help" => i64::from(rules::MAX_BATCH),
        "inventory-error-type" => rules::MAX_KIND as i64,
        "inventory-error-note" => rules::MAX_NOTE as i64,
        _ => i64::from(rules::MAX_NUMBER),
    };
    tr.t_args(key, &Args::new().num("min", 1).num("max", max))
}

fn translated(tr: Translator, errors: Errors) -> HashMap<&'static str, String> {
    errors.into_iter().map(|(field, key)| (field, limited(tr, key))).collect()
}

/// The room's name, with its campus when the school's rooms are on several.
fn room_label(name: &str, campus: Option<&str>, rooms: &[RoomOption]) -> String {
    let several = rooms.iter().filter_map(|r| r.campus.as_deref()).collect::<std::collections::BTreeSet<_>>().len() > 1;
    match campus {
        Some(campus) if several => format!("{name} · {campus}"),
        _ => name.to_string(),
    }
}

/// The rooms a form offers: the open ones, and the one the item is already in.
fn room_choices(tr: Translator, rooms: &[RoomOption], current: Option<Uuid>) -> Vec<Choice> {
    let mut choices = vec![Choice::new("", tr.t("inventory-no-room"))];
    choices.extend(
        rooms
            .iter()
            .filter(|r| !r.archived || Some(r.id) == current)
            .map(|r| Choice::new(r.id.to_string(), room_label(&r.name, r.campus.as_deref(), rooms))),
    );
    choices
}

fn condition_choices(tr: Translator) -> Vec<Choice> {
    vec![Choice::new("good", tr.t("inventory-condition-good")), Choice::new("repair", tr.t("inventory-condition-repair"))]
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "office/inventory.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    notice: Option<String>,
    action: String,
    list: DataView,
    form: Values,
    form_rooms: Vec<Choice>,
    conditions: Vec<Choice>,
    types: Vec<String>,
    number_help: String,
    quantity_help: String,
    errors: HashMap<&'static str, String>,
    open: bool,
}

// The list on the data view (046).

const FILTERS: [&str; 2] = ["room", "type"];
pub(crate) const VIEWS: [&str; 4] = ["service", "good", "repair", "retired"];
/// shortcut: every matching item is read and split here (the views' counts); count in SQL when a
/// school passes this.
const EVERY: i64 = 10_000;

/// The list's state; `number=` of the old address searches.
pub(crate) fn list_state<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> ListState {
    let pairs: Vec<(&str, &str)> = pairs.into_iter().collect();
    let has_q = pairs.iter().any(|(k, v)| *k == "q" && !v.is_empty());
    ListState::parse(
        ListDef {
            views: &VIEWS,
            filters: &FILTERS,
            aliases: &[("state", "good", "view", "good"), ("state", "repair", "view", "repair"), ("state", "retired", "view", "retired")],
        },
        pairs.into_iter().map(|(k, v)| if k == "number" && !has_q { ("q", v) } else { (k, v) }),
    )
}

/// The items of the state's view and every view's count.
pub(crate) async fn records(req: &Request<'_>, state: &ListState) -> Result<(Vec<Item>, [i64; 4]), db::Error> {
    let room = state.filter("room");
    let mut filter = Filter {
        // A number that is not one matches nothing rather than everything.
        number: rules::number(&state.q).unwrap_or(Some(0)),
        room_id: room.parse().ok(),
        no_room: room == "none",
        kind: Some(state.filter("type").to_string()).filter(|k| !k.is_empty()),
        needs_repair: None,
        retired: false,
    };
    let service = inventory::list(&req.tx, &filter, EVERY, 0).await?.0;
    filter.retired = true;
    let retired = inventory::list(&req.tx, &filter, EVERY, 0).await?.0;
    let repair = service.iter().filter(|i| i.needs_repair).count() as i64;
    let counts = [service.len() as i64, service.len() as i64 - repair, repair, retired.len() as i64];
    let items = match state.view.as_str() {
        "retired" => retired,
        "good" => service.into_iter().filter(|i| !i.needs_repair).collect(),
        "repair" => service.into_iter().filter(|i| i.needs_repair).collect(),
        _ => service,
    };
    Ok((items, counts))
}

async fn listing(req: &Request<'_>, auth: &Auth, tr: Translator, state: &ListState, rooms: &[RoomOption], types: &[String]) -> Result<listing::Listing, Problem> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(&req.actor);
    let bulk = format!("{base}/bulk");
    let (items, counts) = records(req, state).await.map_err(|e| auth.internal(e))?;
    let rows = items
        .iter()
        .map(|item| {
            let href = format!("{base}/{}", item.id);
            let number = fmt.digits(&item.number.to_string());
            let room = item.room.as_deref().map_or_else(|| tr.t("inventory-no-room"), |n| room_label(n, item.campus.as_deref(), rooms));
            let condition = if item.needs_repair {
                Cell::chip("late", tr.t("inventory-condition-repair"))
            } else {
                Cell::plain(tr.t("inventory-condition-good"))
            };
            let note = item.note.clone().unwrap_or_default();
            let mut actions = vec![DvAction::link("pencil", tr.t("inventory-action-edit"), href.clone())];
            if !item.retired {
                actions.push(DvAction { danger: true, ..DvAction::link("circle-minus", tr.t("inventory-retire"), format!("{href}#retire-item")) });
            }
            Row {
                id: item.id.to_string(),
                name: format!("{} {number}", item.kind),
                href,
                second: [item.kind.as_str(), room.as_str(), note.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                cells: vec![Cell { ltr: true, ..Cell::plain(number) }, Cell::plain(item.kind.clone()), Cell::plain(room), condition, Cell::plain(note)],
                actions: RowActions { button: None, items: actions },
                day: None,
                selected: false,
                ..Default::default()
            }
        })
        .collect();
    let labels = ["inventory-state-service", "inventory-condition-good", "inventory-condition-repair", "inventory-state-retired"];
    let views = VIEWS.iter().zip(labels).zip(counts).map(|((key, label), n)| (*key, tr.t(label), n)).collect();
    let mut room_choices = vec![("none".to_string(), tr.t("inventory-no-room"))];
    room_choices.extend(
        rooms.iter().filter(|r| !r.archived || r.holds_items).map(|r| (r.id.to_string(), room_label(&r.name, r.campus.as_deref(), rooms))),
    );
    let filters = vec![
        listing::filter("room", tr.t("inventory-room"), room_choices),
        listing::filter("type", tr.t("inventory-type"), types.iter().map(|k| (k.clone(), k.clone())).collect()),
    ];
    let mut kind = listing::column(tr, "type", "inventory-type", 18);
    kind.optional = true;
    let mut room = listing::column(tr, "room", "inventory-room", 20);
    room.optional = true;
    let mut note = listing::column(tr, "note", "inventory-note", 26);
    note.optional = true;
    let mut condition = listing::column(tr, "condition", "inventory-condition", 14);
    condition.trail = true;
    Ok(listing::Listing {
        id: "inventory",
        title_key: "inventory-title",
        base,
        search: Some(tr.t("inventory-number")),
        views,
        filters,
        columns: vec![listing::column(tr, "number", "inventory-number", 12), kind, room, condition, note],
        rows,
        paged: None,
        empty: tr.t("inventory-empty"),
        // Retired items take no change, so their view has nothing to do at once.
        bulk: if state.view == "retired" {
            Vec::new()
        } else {
            CHANGES.map(|(change, icon)| Bulk { icon: icon.into(), label: tr.t(&format!("inventory-bulk-{change}")), action: format!("{bulk}/{change}"), same_tab: true }).to_vec()
        },
    })
}

// ---------------------------------------------------------------------------------------------
// Many items at once (FR-013)

const CHANGES: [(&str, &str); 3] = [("move", "layout-grid"), ("condition", "pencil"), ("retire", "circle-minus")];

/// What a change to many items asks for. The selection posts here from the list, and the page posts it
/// again with the answer.
#[derive(Template)]
#[template(path = "office/inventory_bulk.html")]
struct BulkPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    no_actions: Vec<HeaderAction>,
    title: String,
    /// `move`, `condition` or `retire`.
    change: String,
    count: String,
    action: String,
    back_href: String,
    ids: Vec<Uuid>,
    /// The list's state, so the list comes back as it was.
    state: Vec<(String, String)>,
    rooms: Vec<Choice>,
    conditions: Vec<Choice>,
    room: String,
    condition: String,
    reason: String,
    error: String,
}

/// The items a posted selection means: the ticked ones, or every one of the list's state.
pub(crate) async fn selected(req: &Request<'_>, form: &Form) -> Result<Vec<Uuid>, db::Error> {
    if listing::nothing_chosen(form) {
        return Ok(Vec::new());
    }
    match listing::selection(form) {
        Some(ids) => Ok(ids),
        None => Ok(records(req, &list_state(listing::posted(form))).await?.0.iter().map(|i| i.id).collect()),
    }
}

/// All or none: a selection over the limit is refused, never cut.
pub(crate) fn within_limit(auth: &Auth, ids: &[Uuid]) -> Result<(), Problem> {
    if ids.len() > crate::web::directory_print::MAX_ROWS { Err(auth.problem(ProblemCode::ValidationFailed)) } else { Ok(()) }
}

/// The change a form or a call asks for, or the field that is missing or wrong with its message.
pub(crate) fn many<'a>(change: &str, room: &str, condition: &str, reason: &'a str) -> Result<Many<'a>, (&'static str, &'static str)> {
    match change {
        "move" if room == "none" => Ok(Many::Move(None)),
        "move" => room.parse().map(|id| Many::Move(Some(id))).map_err(|_| ("room", "inventory-error-room")),
        "condition" => match condition {
            "good" => Ok(Many::Condition(false)),
            "repair" => Ok(Many::Condition(true)),
            _ => Err(("condition", "inventory-error-condition")),
        },
        _ if !(3..=200).contains(&reason.chars().count()) || rules::note(reason).is_err() => Err(("reason", "inventory-error-reason")),
        _ => Ok(Many::Retire(reason)),
    }
}

async fn bulk(auth: Auth, Extension(db): Extension<Db>, Path((_, _, change)): Path<(String, String, String)>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    if !CHANGES.iter().any(|(name, _)| *name == change) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let form = Form::parse(&body);
    let state = list_state(listing::posted(&form));
    let list_href = state.href(&base(&req.actor));
    let ids = selected(&req, &form).await.map_err(|e| auth.internal(e))?;
    if ids.is_empty() {
        return Ok(see_other(&list_href));
    }
    within_limit(&auth, &ids)?;
    let (room, condition, reason) = (form.text("to_room"), form.text("condition"), form.text("reason"));
    let mut error = None;
    if form.get("apply").is_some() {
        let done = match many(&change, &room, &condition, &reason) {
            Err((_, key)) => Err(key),
            Ok(asked) => match inventory::change_many(&req, &ids, asked).await {
                Ok(changed) => Ok(changed),
                Err(refusal) => Err(refused(&auth, refusal)?.into_values().next().unwrap_or("inventory-error-room")),
            },
        };
        match done {
            Ok(changed) => {
                req.commit().await.map_err(|e| auth.internal(e))?;
                let join = if list_href.contains('?') { '&' } else { '?' };
                return Ok(see_other(&format!("{list_href}{join}notice=changed&count={changed}")));
            }
            Err(key) => error = Some(key),
        }
    }
    let title = crate::page::translator_for_actor(&req.actor).t(&format!("inventory-bulk-{change}"));
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
    let mut choices = room_choices(tr, &rooms, None);
    choices[0].value = "none".into();
    choices.insert(0, Choice::new("", tr.t("action-choose")));
    let mut conditions = condition_choices(tr);
    conditions.insert(0, Choice::new("", tr.t("action-choose")));
    let page = BulkPage {
        layout,
        tr,
        shell,
        no_actions: Vec::new(),
        title,
        action: format!("{}/bulk/{change}", base(&req.actor)),
        change,
        count: tr.t_args("inventory-count", &Args::new().num("count", ids.len() as i64)),
        back_href: list_href,
        state: state.pairs(),
        ids,
        rooms: choices,
        conditions,
        room,
        condition,
        reason,
        error: error.map_or_else(String::new, |key| limited(tr, key)),
    };
    let status = if error.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    query: &HashMap<String, String>,
    form: Values,
    errors: Errors,
    status: StatusCode,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("inventory-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let state = list_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx).await.map_err(|e| auth.internal(e))?;
    let next = inventory::next_number(&req.tx).await.map_err(|e| auth.internal(e))?;
    let list = listing(req, auth, tr, &state, &rooms, &types).await?;
    let notice = match query.get("notice").map(String::as_str) {
        Some("added") => Some(tr.t("inventory-notice-added")),
        Some("changed") => {
            let count = query.get("count").and_then(|c| c.parse().ok()).unwrap_or(0);
            Some(tr.t_args("inventory-notice-changed", &Args::new().num("count", count)))
        }
        _ => None,
    };
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        actions: vec![HeaderAction { icon: "plus".into(), label: tr.t("inventory-add"), href: "#add-item".into() }],
        notice,
        list: listing::view_of(list, tr, &fmt, &state),
        form_rooms: room_choices(tr, &rooms, None),
        conditions: condition_choices(tr),
        types,
        number_help: tr.t_args("inventory-number-help", &Args::new().str("next", fmt.digits(&next.to_string()))),
        quantity_help: limited(tr, "inventory-quantity-help"),
        open: !errors.is_empty(),
        errors: translated(tr, errors),
        form,
        action: base(actor),
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn list(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        let tr = crate::page::translator_for_actor(&req.actor);
        let fmt = SchoolFormat::new(&req.actor.school, tr);
        let state = list_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
        let types = inventory::kinds(&req.tx).await.map_err(|e| auth.internal(e))?;
        let list = listing(&req, &auth, tr, &state, &rooms, &types).await?;
        let view = listing::view_of(list, tr, &fmt, &state);
        return Ok(no_store(render(StatusCode::OK, &crate::data_view::Fragment { v: view }, &headers)?));
    }
    respond(&req, &auth, &query, Values::default(), Errors::new(), StatusCode::OK).await
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    print_items(req, &auth, &services, &Form::parse(&body)).await
}

/// The web's and the API's print of the list; the caller has checked the action.
pub(crate) async fn print_items(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = list_state(listing::posted(form));
    let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx).await.map_err(|e| auth.internal(e))?;
    let list = listing(&req, auth, tr, &state, &rooms, &types).await?;
    listing::print_listing(list, req, auth, services, tr, &state, form).await
}

async fn add(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    let values = Values::of(&Form::parse(&body));
    let quantity = rules::quantity(&values.quantity);
    let checked = values.check();
    let (quantity, number, input) = match (quantity, checked) {
        (Ok(quantity), Ok((number, input))) => (quantity, number, input),
        (quantity, checked) => {
            let mut errors = checked.err().unwrap_or_default();
            if let Err(key) = quantity {
                errors.insert("quantity", key);
            }
            return respond(&req, &auth, &auth.filters, values, errors, StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    };
    let ids: Vec<Uuid> = (0..quantity).map(|_| uuid_v7((config.now_ms)())).collect();
    match inventory::add(&req, &ids, number, &input).await {
        Ok(_) => {
            let to = format!("{}?notice=added", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(refusal) => {
            let errors = refused(&auth, refusal)?;
            // The refused insert aborted the transaction.
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            respond(&req, &auth, &auth.filters, values, errors, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// One item

#[derive(Template)]
#[template(path = "office/inventory_item.html")]
#[allow(dead_code)]
struct ItemPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    action: String,
    retired: bool,
    facts: Vec<crate::ui::Detail>,
    form: Values,
    rooms: Vec<Choice>,
    conditions: Vec<Choice>,
    types: Vec<String>,
    errors: HashMap<&'static str, String>,
    history: DataView,
}

/// What happened to an item, newest first.
async fn history_list(req: &Request<'_>, tr: Translator, id: Uuid, state: &ListState) -> db::Result<DataView> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut list = listing::empty_list(tr, "item-history", tr.t("inventory-history"), format!("{}/{id}", base(&req.actor)), state, tr.t("audit-empty"));
    list.columns = vec![
        listing::column(tr, "action", "audit-col-action", 24),
        listing::column(tr, "when", "audit-col-when", 18),
        listing::column(tr, "who", "audit-col-who", 18),
        listing::column(tr, "details", "audit-col-details", 0),
        listing::column(tr, "reason", "audit-col-reason", 18),
    ];
    list.rows = inventory::history(&req.tx, id)
        .await?
        .into_iter()
        .map(|row| {
            let who = row.actor_name_ar.or(row.actor_name_latin).unwrap_or_else(|| tr.t("audit-actor-unknown"));
            let (action, when) = (action_text(tr, &row.action), fmt.datetime(row.at));
            Row {
                id: row.id.to_string(),
                name: action.clone(),
                second: format!("{when} · {who}"),
                cells: vec![
                    Cell::plain(action),
                    Cell::plain(when),
                    Cell::plain(who),
                    Cell::plain(listing::dash(change_lines(&req.actor, tr, &fmt, &row.action, &row.changes).join(" · "))),
                    Cell::plain(listing::dash(row.reason.unwrap_or_default())),
                ],
                ..Row::default()
            }
        })
        .collect();
    Ok(list)
}

async fn print_history(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    history_document(req, &auth, &services, id, &Form::parse(&body)).await
}

/// The document of an item's history, for the web and the API; the caller has checked the action.
pub(crate) async fn history_document(req: Request<'_>, auth: &Auth, services: &Services, id: Uuid, form: &Form) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(listing::PLAIN, form.pairs());
    let list = history_list(&req, tr, id, &state).await.map_err(|e| auth.internal(e))?;
    listing::print_rows(req, auth, services, list, &state, "item-history", "inventory-history", form).await
}

async fn show(
    req: &Request<'_>,
    auth: &Auth,
    id: Uuid,
    notice: Option<&str>,
    typed: Option<(Values, Errors)>,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let item: Item = inventory::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let number = fmt.digits(&item.number.to_string());
    let title = format!("{} {number}", item.kind);
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx).await.map_err(|e| auth.internal(e))?;
    let state = ListState::parse(listing::PLAIN, []);
    let mut history = listing::paged(history_list(req, tr, id, &state).await.map_err(|e| auth.internal(e))?, &state, &fmt);
    history.print = format!("{}/{id}/history/print", base(actor));
    let room = item.room.as_deref().map_or_else(|| tr.t("inventory-no-room"), |n| room_label(n, item.campus.as_deref(), &rooms));
    let fact = |key: &str, value: String| crate::ui::Detail { label: tr.t(key), value, ltr: false };
    let facts = vec![
        fact("inventory-number", number),
        fact("inventory-type", item.kind.clone()),
        fact("inventory-room", room),
        fact("inventory-condition", tr.t(if item.needs_repair { "inventory-condition-repair" } else { "inventory-condition-good" })),
        fact("inventory-note", item.note.clone().unwrap_or_default()),
    ];
    let status = if typed.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    let (form, errors) = typed.unwrap_or_else(|| {
        let saved = Values {
            number: item.number.to_string(),
            quantity: String::new(),
            kind: item.kind.clone(),
            room: item.room_id.map(|r| r.to_string()).unwrap_or_default(),
            needs_repair: item.needs_repair,
            note: item.note.clone().unwrap_or_default(),
        };
        (saved, Errors::new())
    });
    let base = base(actor);
    let page = ItemPage {
        layout,
        tr,
        shell,
        title,
        actions: Vec::new(),
        back_href: base.clone(),
        notice: notice.map(|key| tr.t(key)),
        action: format!("{base}/{id}"),
        retired: item.retired,
        facts,
        form,
        rooms: room_choices(tr, &rooms, item.room_id),
        conditions: condition_choices(tr),
        types,
        errors: translated(tr, errors),
        history,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn detail(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    let notice = match query.get("notice").map(String::as_str) {
        Some("saved") => Some("inventory-notice-saved"),
        Some("retired") => Some("inventory-notice-retired"),
        Some("restored") => Some("inventory-notice-restored"),
        _ => None,
    };
    show(&req, &auth, id, notice, None).await
}

async fn update(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    let values = Values::of(&Form::parse(&body));
    let (number, input) = match values.check() {
        Ok((Some(number), input)) => (number, input),
        // An item always has a number: blank is only "propose one" when adding.
        Ok((None, _)) => {
            return show(&req, &auth, id, None, Some((values, Errors::from([("number", "inventory-error-number")])))).await;
        }
        Err(errors) => return show(&req, &auth, id, None, Some((values, errors))).await,
    };
    match inventory::update(&req, id, number, &input).await {
        Ok(()) => {
            let to = format!("{}/{id}?notice=saved", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(refusal) => {
            let errors = refused(&auth, refusal)?;
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            show(&req, &auth, id, None, Some((values, errors))).await
        }
    }
}

async fn set_retired(auth: Auth, db: Db, id: Uuid, retire: bool, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    let reason = Form::parse(&body).text("reason");
    // The dialog asks for three characters; the server checks again.
    if !(3..=200).contains(&reason.chars().count()) || rules::note(&reason).is_err() {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    if let Err(refusal) = inventory::set_retired(&req, id, retire, &reason).await {
        refused(&auth, refusal)?;
    }
    let notice = if retire { "retired" } else { "restored" };
    let to = format!("{}/{id}?notice={notice}", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn retire(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    set_retired(auth, db, id, true, body).await
}

async fn restore(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    set_retired(auth, db, id, false, body).await
}
