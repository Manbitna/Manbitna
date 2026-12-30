//! Choose payer (046 `lists.md`, `directories-rest`): who to take a payment from. Views: with a
//! balance, all. The total is the sum of the rows shown, in integer minor units.

use axum::body::Bytes;
use axum::extract::Query;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::tuition::reads;
use domain::Action;
use domain::directory_views::owes;
use uuid::Uuid;

use super::{Money, base, guard};
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::page::{may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::Cell;
use crate::web::listing;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition/payers", get(index))
        .route("/s/{slug}/{role}/finance/tuition/payers/print", post(print))
}

const DEF: ListDef<'static> = ListDef { views: &["balance", "all"], filters: &[], aliases: &[] };

/// The most payers one read holds: a school of the pilot has a few hundred.
const LIMIT: i64 = 2000;

/// The list with every result of `state`, or of the selection, and the total row of its document.
async fn build(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<String>), Problem> {
    let tr = translator_for_actor(&req.actor);
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let b = base(&req.actor);
    let path = format!("{b}/payers");
    let contact = req.actor.has_permission(domain::Permission::ContactVisibility);
    let q: String = state.q.chars().take(80).collect();
    let mut rows = reads::payer_rows(&req.tx, req.actor.school.today, &q, LIMIT).await.map_err(|e| auth.internal(e))?;
    let with_balance = rows.iter().filter(|r| owes(r.outstanding)).count();
    let all = rows.len();
    rows.retain(|r| (state.view == "all" || owes(r.outstanding)) && listing::chosen(ids, r.id));
    let total: i64 = rows.iter().map(|r| r.outstanding).sum();

    let mut list = listing::empty_list(tr, "payers", tr.t("tuition-pick-payer"), path.clone(), state, tr.t("tuition-payers-empty"));
    list.search = Some((tr.t(if contact { "tuition-payer-search-contact" } else { "tuition-payer-search" }), state.q.clone()));
    list.views = listing::views(state, &path, &fmt, &[("balance", tr.t("dv-view-with-balance"), with_balance), ("all", tr.t("dv-all"), all)]);
    list.columns = vec![
        listing::column(tr, "name", "ui-col-name", 34),
        listing::column(tr, "children", "tuition-children", 40),
        listing::numeric(listing::column(tr, "outstanding", "tuition-outstanding", 22)),
    ];
    list.columns[2].trail = true;
    if contact {
        list.columns[1].width = 28;
        list.columns.insert(2, listing::column(tr, "phone", "guardians-col-number", 14));
    }
    let record = may(&req.actor, Action::RecordTuition);
    list.rows = rows
        .into_iter()
        .map(|r| {
            let href = format!("{b}/payers/{}", r.id);
            let mut items = Vec::new();
            if record {
                items.push(RowAction::link("banknote", tr.t("tuition-record-payment"), format!("{href}/payments/new")));
            }
            items.push(RowAction::link("file-text", tr.t("tuition-open-account"), href.clone()));
            let owed = money.show(r.outstanding);
            let mut cells = vec![Cell::plain(r.name.clone()), Cell::plain(r.children.clone()), Cell::ltr_text(owed)];
            let mut second = r.children;
            if contact {
                let phone = r.phone.as_deref().map(|n| arabic::digits::localise_digits(&domain::phone::display(n, &req.actor.school.phone_region), tr.digits));
                if let (Some(shown), Some(number)) = (&phone, &r.phone) {
                    second = format!("\u{2066}{shown}\u{2069} · {second}");
                    items.push(RowAction::link("phone", tr.t("call-action"), format!("tel:{number}")));
                }
                cells.insert(2, phone.map_or_else(|| Cell::plain("–"), Cell::ltr_text));
            }
            Row {
                id: r.id.to_string(),
                name: r.name.clone(),
                cells,
                second,
                href,
                actions: RowActions { button: None, items },
                ..Row::default()
            }
        })
        .collect();
    list.totals = vec![(tr.t("tuition-outstanding"), money.show(total))];
    let mut line = vec![tr.t("dv-total"), String::new(), money.show(total)];
    if contact {
        line.insert(2, String::new());
    }
    Ok((list, line))
}

async fn index(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (list, _) = build(&req, &auth, &state, None).await?;
    let list = listing::paged(list, &state, &SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor)));
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let (layout, shell, f) = super::frame(&req, &auth, "tuition-pick-payer", "", Some(base(&req.actor))).await?;
    let page = listing::ListPage { layout, tr: f.tr, shell, title: f.title, actions: Vec::new(), back_href: f.back_href, notice: None, list };
    listing::page(&page, &headers)
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

async fn print_list(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, total) = build(&req, &auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "payers", "tuition-pick-payer", total, ids.is_some());
    listing::print(req, &auth, services, form, table).await
}
