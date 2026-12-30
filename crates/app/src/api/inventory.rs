//! School inventory JSON API (021 FR-010 to FR-012; contracts/openapi.yaml of 021). The reads and
//! writes are the web pages' (`db::inventory`) and the input rules are `domain::inventory`: this
//! module only checks the action, reads the body and shapes JSON. A refused field is 422
//! `validation_failed` with one localised message per field, as on the web form.

use std::collections::BTreeMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::inventory::{self, Item, ItemInput, Refusal};
use domain::Action;
use domain::inventory as rules;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::{may, translator_for_actor};
use crate::services::Services;
use crate::web::listing::ApiPrint;
use crate::web::office::inventory::{PAGE, VIEWS, limited, list_state, many, print_items, records, selected, within_limit};

pub fn routes() -> Router<Config> {
    const I: &str = "/api/v1/m/{membershipId}/inventory";
    Router::new()
        .route(I, get(list).post(add))
        .route(&format!("{I}/print"), post(print))
        .route(&format!("{I}/options"), get(options))
        .route(&format!("{I}/bulk"), post(bulk))
        .route(&format!("{I}/{{itemId}}"), get(show).put(update))
        .route(&format!("{I}/{{itemId}}/history/print"), post(print_history))
        .route(&format!("{I}/{{itemId}}/retire"), post(retire))
        .route(&format!("{I}/{{itemId}}/restore"), post(restore))
}

/// Opens the request and checks `ManageInventory` (FR-008): any other role is 403.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        if !may(&$req.actor, Action::ManageInventory) {
            return Err($auth.problem(ProblemCode::Forbidden));
        }
    };
}

fn item_json(i: &Item) -> Value {
    json!({
        "id": i.id, "number": i.number, "type": i.kind, "roomId": i.room_id, "roomName": i.room, "campus": i.campus,
        "condition": if i.needs_repair { "repair" } else { "good" }, "note": i.note, "retired": i.retired,
    })
}

/// 422 with a message per field; `fields` are the keys of the translation catalogue.
fn refused_fields(auth: &Auth, tr: i18n::Translator, fields: BTreeMap<&str, &str>) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    for (field, key) in fields {
        p.errors.insert(field.to_string(), limited(tr, key));
    }
    p
}

/// The problem a refusal of `db::inventory` is.
fn refusal(auth: &Auth, tr: i18n::Translator, r: Refusal) -> Problem {
    let field = match r {
        Refusal::NumberTaken => ("number", "inventory-error-taken"),
        Refusal::NumberOutOfRange => ("number", "inventory-error-number"),
        Refusal::Room => ("room", "inventory-error-room"),
        Refusal::NotFound => return auth.problem(ProblemCode::NotFound),
        Refusal::Retired => return auth.problem(ProblemCode::Forbidden),
        Refusal::Db(e) => return auth.internal(e),
    };
    refused_fields(auth, tr, BTreeMap::from([field]))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fields {
    number: Option<i64>,
    quantity: Option<i64>,
    #[serde(rename = "type")]
    kind: String,
    room_id: Option<Uuid>,
    condition: String,
    note: Option<String>,
}

impl Fields {
    /// The checked input: the web form's rules on the same text.
    fn check(&self, require_number: bool) -> Result<(Option<i32>, ItemInput), BTreeMap<&'static str, &'static str>> {
        let mut errors = BTreeMap::new();
        let number = match self.number {
            None if !require_number => None,
            None => {
                errors.insert("number", "inventory-error-number");
                None
            }
            Some(n) => rules::number(&n.to_string()).ok().flatten().or_else(|| {
                errors.insert("number", "inventory-error-number");
                None
            }),
        };
        let kind = rules::kind(&self.kind).map_err(|k| errors.insert("type", k)).ok();
        let note = rules::note(self.note.as_deref().unwrap_or("")).map_err(|k| errors.insert("note", k)).ok();
        if !matches!(self.condition.as_str(), "good" | "repair") {
            errors.insert("condition", "inventory-error-condition");
        }
        match (kind, note) {
            (Some(kind), Some(note)) if errors.is_empty() => {
                Ok((number, ItemInput { kind, room_id: self.room_id, needs_repair: self.condition == "repair", note }))
            }
            _ => Err(errors),
        }
    }
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<std::collections::HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let bad = |field: &'static str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert(field.to_string(), auth.translator.t(ProblemCode::ValidationFailed.title_key()));
        p
    };
    let number = match q.get("number").filter(|v| !v.is_empty()) {
        Some(v) => Some(rules::number(v).ok().flatten().ok_or_else(|| bad("number"))?),
        None => None,
    };
    let room_id = q.get("roomId").filter(|v| !v.is_empty()).map(|v| v.parse::<Uuid>().map_err(|_| bad("roomId"))).transpose()?;
    let flag = |key: &str| q.get(key).is_some_and(|v| v == "true");
    let needs_repair = match q.get("condition").map(String::as_str) {
        None | Some("") => None,
        Some("good") => Some(false),
        Some("repair") => Some(true),
        Some(_) => return Err(bad("condition")),
    };
    let offset = match q.get("cursor").filter(|v| !v.is_empty()) {
        Some(c) => c.parse::<i64>().ok().filter(|o| *o > 0).ok_or_else(|| bad("cursor"))?,
        None => 0,
    };
    let retired = flag("retired");
    let view = q.get("view").map(String::as_str).filter(|v| !v.is_empty()).unwrap_or(if retired { "retired" } else { "service" });
    if !VIEWS.contains(&view) {
        return Err(bad("view"));
    }
    let number = number.map(|n| n.to_string()).unwrap_or_default();
    let room = if flag("noRoom") { "none".to_string() } else { room_id.map(|r| r.to_string()).unwrap_or_default() };
    let state = list_state([
        ("view", view),
        ("q", number.as_str()),
        ("room", room.as_str()),
        ("type", q.get("type").map_or("", |k| k.trim())),
    ]);
    let (mut items, counts) = records(&req, &state).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    if let Some(wanted) = needs_repair {
        items.retain(|i| i.needs_repair == wanted);
    }
    let total = items.len() as i64;
    let next = (offset + PAGE < total).then(|| (offset + PAGE).to_string());
    let items: Vec<Value> = items.iter().skip(offset as usize).take(PAGE as usize).map(item_json).collect();
    let views: Vec<Value> = VIEWS.iter().zip(counts).map(|(key, count)| json!({ "key": key, "count": count })).collect();
    Ok(reply(StatusCode::OK, &json!({ "items": items, "total": total, "nextCursor": next, "views": views })))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let asked: ApiPrint = serde_json::from_slice(&body).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    begin!(auth, db, conn, req);
    print_items(req, &auth, &services, &asked.form(&["room", "type"])).await
}

/// openapi `InventoryBulk`: one change to the selected items, all or none (FR-013).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BulkChange {
    change: String,
    room_id: Option<Uuid>,
    condition: Option<String>,
    reason: Option<String>,
    #[serde(flatten)]
    selection: ApiPrint,
}

async fn bulk(auth: Auth, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let asked: BulkChange = read_json(&headers, &body)?;
    if !["move", "condition", "retire"].contains(&asked.change.as_str()) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let room = asked.room_id.map_or_else(|| "none".to_string(), |id| id.to_string());
    let reason = asked.reason.as_deref().unwrap_or("").trim().to_string();
    let change = many(&asked.change, &room, asked.condition.as_deref().unwrap_or(""), &reason).map_err(|(field, key)| refused_fields(&auth, tr, BTreeMap::from([(field, key)])))?;
    let ids = selected(&req, &asked.selection.form(&["room", "type"])).await.map_err(|e| auth.internal(e))?;
    within_limit(&auth, &ids)?;
    let changed = inventory::change_many(&req, &ids, change).await.map_err(|r| refusal(&auth, tr, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "changed": changed })))
}

async fn options(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let rooms = inventory::rooms(&req.tx).await.map_err(|e| auth.internal(e))?;
    let types = inventory::kinds(&req.tx).await.map_err(|e| auth.internal(e))?;
    let next = inventory::next_number(&req.tx).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let rooms: Vec<Value> = rooms.iter().filter(|r| !r.archived).map(|r| json!({ "id": r.id, "name": r.name, "campus": r.campus })).collect();
    Ok(reply(StatusCode::OK, &json!({ "nextNumber": next, "types": types, "rooms": rooms })))
}

async fn add(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let fields: Fields = read_json(&headers, &body)?;
    let quantity = match fields.quantity {
        None => Ok(1),
        Some(n) => rules::quantity(&n.to_string()),
    };
    let checked = fields.check(false);
    let (quantity, number, input) = match (quantity, checked) {
        (Ok(q), Ok((n, i))) => (q, n, i),
        (q, c) => {
            let mut errors = c.err().unwrap_or_default();
            if let Err(key) = q {
                errors.insert("quantity", key);
            }
            return Err(refused_fields(&auth, tr, errors));
        }
    };
    let ids: Vec<Uuid> = (0..quantity).map(|_| uuid_v7((config.now_ms)())).collect();
    let first = inventory::add(&req, &ids, number, &input).await.map_err(|r| refusal(&auth, tr, r))?;
    let items = numbered(&req, &auth, &ids).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &json!({ "firstNumber": first, "quantity": quantity, "items": items })))
}

/// The items just added, by number.
async fn numbered(req: &Request<'_>, auth: &Auth, ids: &[Uuid]) -> Result<Vec<Value>, Problem> {
    let mut items = Vec::with_capacity(ids.len());
    for id in ids {
        let item = inventory::get(&req.tx, *id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        items.push(item);
    }
    items.sort_by_key(|i| i.number);
    Ok(items.iter().map(item_json).collect())
}

/// openapi `HistoryEntry` `changes`: the audit pairs as `{field, from, to}`.
fn changes_json(changes: &Value) -> Vec<Value> {
    let Some(map) = changes.as_object() else { return Vec::new() };
    map.iter()
        .filter_map(|(field, pair)| {
            let [from, to] = pair.as_array()?.as_slice() else { return None };
            let (field, from, to) = match field.as_str() {
                "item_number" => ("number", from.clone(), to.clone()),
                "needs_repair" => ("condition", condition(from), condition(to)),
                other => (other, from.clone(), to.clone()),
            };
            Some(json!({ "field": field, "from": from, "to": to }))
        })
        .collect()
}

fn condition(v: &Value) -> Value {
    v.as_bool().map_or(Value::Null, |b| json!(if b { "repair" } else { "good" }))
}

fn action_word(action: &str) -> &str {
    action.strip_prefix("inventory_item.").unwrap_or(action)
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, item_id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let item = inventory::get(&req.tx, item_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let history = inventory::history(&req.tx, item_id).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let history: Vec<Value> = history
        .iter()
        .map(|h| {
            json!({
                "at": h.at.to_rfc3339(), "actorName": h.actor_name_ar.as_ref().or(h.actor_name_latin.as_ref()),
                "action": action_word(&h.action), "reason": h.reason, "changes": changes_json(&h.changes),
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "item": item_json(&item), "history": history })))
}

async fn update(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, item_id)): Path<(Uuid, Uuid)>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let fields: Fields = read_json(&headers, &body)?;
    // An item always has a number: blank only means "propose one" when adding.
    let (number, input) = match fields.check(true) {
        Ok((Some(number), input)) => (number, input),
        Ok((None, _)) => return Err(refused_fields(&auth, tr, BTreeMap::from([("number", "inventory-error-number")]))),
        Err(errors) => return Err(refused_fields(&auth, tr, errors)),
    };
    inventory::update(&req, item_id, number, &input).await.map_err(|r| refusal(&auth, tr, r))?;
    let item = inventory::get(&req.tx, item_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &item_json(&item)))
}

#[derive(Deserialize)]
struct Reason {
    reason: String,
}

async fn set_retired(auth: Auth, db: Db, item_id: Uuid, retire: bool, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let Reason { reason } = read_json(&headers, &body)?;
    let reason = reason.trim().to_string();
    // The dialog asks for three characters; the server checks again.
    if !(3..=200).contains(&reason.chars().count()) || rules::note(&reason).is_err() {
        return Err(refused_fields(&auth, tr, BTreeMap::from([("reason", "inventory-error-reason")])));
    }
    inventory::set_retired(&req, item_id, retire, &reason).await.map_err(|r| refusal(&auth, tr, r))?;
    let item = inventory::get(&req.tx, item_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &item_json(&item)))
}

async fn retire(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    set_retired(auth, db, id, true, headers, body).await
}

async fn restore(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    set_retired(auth, db, id, false, headers, body).await
}

async fn print_history(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path((_, item_id)): Path<(String, Uuid)>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    begin!(auth, db, conn, req);
    crate::web::office::inventory::history_document(req, &auth, &services, item_id, &form).await
}
