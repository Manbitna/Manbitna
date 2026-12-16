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
use db::inventory::{self, Filter, Item, ItemInput, Refusal, RoomOption};
use domain::Action;
use domain::inventory as rules;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, Column, HeaderAction, TableRow};
use crate::ui_forms::Choice;
use crate::web::admin::audit::{action_text, change_lines};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render, see_other};

pub(crate) const PAGE: i64 = 50;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/office/inventory";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/{{id}}"), get(detail).post(update))
        .route(&format!("{base}/{{id}}/retire"), post(retire))
        .route(&format!("{base}/{{id}}/restore"), post(restore))
}

fn base(actor: &Actor) -> String {
    school_path(
        &actor.school.slug,
        format_args!("/{}/office/inventory", actor.role.as_str()),
    )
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
        let number = rules::number(&self.number)
            .map_err(|k| errors.insert("number", k))
            .ok();
        let kind = rules::kind(&self.kind)
            .map_err(|k| errors.insert("type", k))
            .ok();
        let note = rules::note(&self.note)
            .map_err(|k| errors.insert("note", k))
            .ok();
        let room_id = match self.room.as_str() {
            "" => Some(None),
            id => id.parse().ok().map(Some),
        };
        if room_id.is_none() {
            errors.insert("room", "inventory-error-room");
        }
        match (number, kind, note, room_id) {
            (Some(number), Some(kind), Some(note), Some(room_id)) if errors.is_empty() => Ok((
                number,
                ItemInput {
                    kind,
                    room_id,
                    needs_repair: self.needs_repair,
                    note,
                },
            )),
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
    errors
        .into_iter()
        .map(|(field, key)| (field, limited(tr, key)))
        .collect()
}

/// The room's name, with its campus when the school's rooms are on several.
fn room_label(name: &str, campus: Option<&str>, rooms: &[RoomOption]) -> String {
    let several = rooms
        .iter()
        .filter_map(|r| r.campus.as_deref())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        > 1;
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
            .map(|r| {
                Choice::new(
                    r.id.to_string(),
                    room_label(&r.name, r.campus.as_deref(), rooms),
                )
            }),
    );
    choices
}

fn condition_choices(tr: Translator) -> Vec<Choice> {
    vec![
        Choice::new("good", tr.t("inventory-condition-good")),
        Choice::new("repair", tr.t("inventory-condition-repair")),
    ]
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
    number: String,
    room: String,
    rooms: Vec<Choice>,
    kind: String,
    kinds: Vec<Choice>,
    state: String,
    states: Vec<Choice>,
    count: String,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    empty: String,
    next_href: Option<String>,
    form: Values,
    form_rooms: Vec<Choice>,
    conditions: Vec<Choice>,
    types: Vec<String>,
    number_help: String,
    quantity_help: String,
    errors: HashMap<&'static str, String>,
    open: bool,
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
    let base = base(actor);
    let text = |key: &str| {
        query
            .get(key)
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    };
    let (number, room, kind, state) = (text("number"), text("room"), text("type"), text("state"));
    let offset = text("cursor")
        .parse::<i64>()
        .ok()
        .filter(|o| *o > 0)
        .unwrap_or(0);

    let filter = Filter {
        // A number that is not one matches nothing rather than everything.
        number: rules::number(&number).unwrap_or(Some(0)),
        room_id: room.parse().ok(),
        no_room: room == "none",
        kind: Some(kind.clone()).filter(|k| !k.is_empty()),
        needs_repair: match state.as_str() {
            "good" => Some(false),
            "repair" => Some(true),
            _ => None,
        },
        retired: state == "retired",
    };
    let (items, total) = inventory::list(&req.tx, &filter, PAGE, offset)
        .await
        .map_err(|e| auth.internal(e))?;
    let rooms = inventory::rooms(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let next = inventory::next_number(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;

    let table = items
        .iter()
        .map(|item| {
            let (chip_kind, chip_label) = match item.needs_repair {
                true => ("late", tr.t("inventory-condition-repair")),
                false => ("", String::new()),
            };
            TableRow {
                cells: vec![
                    Cell {
                        ltr: true,
                        ..Cell::link(
                            fmt.digits(&item.number.to_string()),
                            format!("{base}/{}", item.id),
                        )
                    },
                    Cell::plain(item.kind.clone()),
                    Cell::plain(item.room.as_deref().map_or_else(
                        || tr.t("inventory-no-room"),
                        |n| room_label(n, item.campus.as_deref(), &rooms),
                    )),
                    Cell {
                        chip_kind: chip_kind.into(),
                        chip_label,
                        ..Cell::plain(if item.needs_repair {
                            String::new()
                        } else {
                            tr.t("inventory-condition-good")
                        })
                    },
                    Cell::plain(item.note.clone().unwrap_or_default()),
                ],
                testid: format!("item-{}", item.number),
                ..TableRow::default()
            }
        })
        .collect();

    let mut room_filter = vec![
        Choice::new("", tr.t("inventory-filter-all-rooms")),
        Choice::new("none", tr.t("inventory-no-room")),
    ];
    room_filter.extend(
        rooms
            .iter()
            .filter(|r| !r.archived || r.holds_items)
            .map(|r| {
                Choice::new(
                    r.id.to_string(),
                    room_label(&r.name, r.campus.as_deref(), &rooms),
                )
            }),
    );
    let mut kind_filter = vec![Choice::new("", tr.t("inventory-filter-all-types"))];
    kind_filter.extend(types.iter().map(|k| Choice::new(k.clone(), k.clone())));
    let states = [
        ("", "inventory-state-service"),
        ("good", "inventory-condition-good"),
        ("repair", "inventory-condition-repair"),
        ("retired", "inventory-state-retired"),
    ]
    .map(|(v, k)| Choice::new(v, tr.t(k)))
    .to_vec();
    let next_href = (offset + (items.len() as i64) < total).then(|| {
        format!(
            "{base}?number={}&room={}&type={}&state={}&cursor={}",
            url_encode(&number),
            url_encode(&room),
            url_encode(&kind),
            url_encode(&state),
            offset + PAGE
        )
    });
    let notice = match query.get("notice").map(String::as_str) {
        Some("added") => Some(tr.t("inventory-notice-added")),
        _ => None,
    };
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        actions: vec![HeaderAction {
            icon: "plus".into(),
            label: tr.t("inventory-add"),
            href: "#add-item".into(),
        }],
        notice,
        count: tr.t_args("inventory-count", &Args::new().num("count", total)),
        columns: [
            "inventory-number",
            "inventory-type",
            "inventory-room",
            "inventory-condition",
            "inventory-note",
        ]
        .map(|k| Column {
            label: tr.t(k),
            ..Column::default()
        })
        .to_vec(),
        table,
        empty: tr.t("inventory-empty"),
        next_href,
        number,
        room,
        rooms: room_filter,
        kind,
        kinds: kind_filter,
        state,
        states,
        form_rooms: room_choices(tr, &rooms, None),
        conditions: condition_choices(tr),
        types,
        number_help: tr.t_args(
            "inventory-number-help",
            &Args::new().str("next", fmt.digits(&next.to_string())),
        ),
        quantity_help: limited(tr, "inventory-quantity-help"),
        open: !errors.is_empty(),
        errors: translated(tr, errors),
        form,
        action: base,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInventory)?;
    respond(
        &req,
        &auth,
        &query,
        Values::default(),
        Errors::new(),
        StatusCode::OK,
    )
    .await
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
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
            return respond(
                &req,
                &auth,
                &HashMap::new(),
                values,
                errors,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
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
            drop(req);
            let req = auth.begin(&mut conn).await?;
            respond(
                &req,
                &auth,
                &HashMap::new(),
                values,
                errors,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// One item

struct Event {
    heading: String,
    changes: Vec<String>,
    reason: Option<String>,
}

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
    history: Vec<Event>,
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
    let rooms = inventory::rooms(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let history = inventory::history(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .map(|row| {
            let name = row
                .actor_name_ar
                .or(row.actor_name_latin)
                .unwrap_or_else(|| tr.t("audit-actor-unknown"));
            Event {
                heading: format!(
                    "{} · {} · {name}",
                    action_text(tr, &row.action),
                    fmt.datetime(row.at)
                ),
                changes: change_lines(tr, &row.changes),
                reason: row.reason,
            }
        })
        .collect();
    let room = item.room.as_deref().map_or_else(
        || tr.t("inventory-no-room"),
        |n| room_label(n, item.campus.as_deref(), &rooms),
    );
    let fact = |key: &str, value: String| crate::ui::Detail {
        label: tr.t(key),
        value,
        ltr: false,
    };
    let facts = vec![
        fact("inventory-number", number),
        fact("inventory-type", item.kind.clone()),
        fact("inventory-room", room),
        fact(
            "inventory-condition",
            tr.t(if item.needs_repair {
                "inventory-condition-repair"
            } else {
                "inventory-condition-good"
            }),
        ),
        fact("inventory-note", item.note.clone().unwrap_or_default()),
    ];
    let status = if typed.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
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
            return show(
                &req,
                &auth,
                id,
                None,
                Some((values, Errors::from([("number", "inventory-error-number")]))),
            )
            .await;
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
            drop(req);
            let req = auth.begin(&mut conn).await?;
            show(&req, &auth, id, None, Some((values, errors))).await
        }
    }
}

async fn set_retired(
    auth: Auth,
    db: Db,
    id: Uuid,
    retire: bool,
    body: Bytes,
) -> Result<Response, Problem> {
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

async fn retire(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    set_retired(auth, db, id, true, body).await
}

async fn restore(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
    body: Bytes,
) -> Result<Response, Problem> {
    set_retired(auth, db, id, false, body).await
}
