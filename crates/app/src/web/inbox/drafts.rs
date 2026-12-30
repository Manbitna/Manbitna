//! Drafts to publish as a data view (046 T018): the sender's own drafts, filtered by class, printed, and
//! published together after a confirmation that names what each one says and whom it reaches.

use super::*;
use crate::data_view::{Action as RowAction, Bulk, DataView, ListDef, ListState, Row, RowActions};
use crate::queue::{self, Item, Spec};
use crate::render::SchoolFormat;
use crate::ui::Cell;

/// The most drafts of one bulk publish: each is checked and sent in its own transaction, inside the
/// Worker's subrequest budget.
const MAX_BULK: usize = 10;
const SORTS: [&str; 2] = ["order", "text"];
pub(crate) const DEF: ListDef<'static> = ListDef { views: &[], filters: &["group"], aliases: &[] };

pub(crate) fn spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "drafts",
        base,
        title_key: "inbox-drafts",
        views: Vec::new(),
        filters: vec![("group", tr.t("ui-col-group"))],
        columns: vec![("text", tr.t("inbox-drafts-col-text"), 0), ("audience", tr.t("inbox-audience"), 28)],
        search_label: Some(tr.t("inbox-drafts-search")),
        empty: tr.t("inbox-no-drafts"),
    }
}

fn excerpt(tr: Translator, d: &Draft) -> String {
    if let Some(title) = &d.content.title { title.clone() } else if d.content.body.trim().is_empty() { tr.t("inbox-empty-draft") } else { d.content.body.chars().take(120).collect() }
}

/// The caller's drafts, never anyone else's (the query is scoped to the membership).
pub(crate) async fn load(req: &Request<'_>, tr: Translator) -> Result<(Vec<Item>, Vec<Draft>), Refusal> {
    // shortcut: the first 200 drafts of one sender; more needs paging in SQL.
    let mut drafts = inbox::list_drafts(req, None, 201).await?;
    let cut = drafts.len() > 200;
    drafts.truncate(200);
    let classes: Vec<(Uuid, String)> = match inbox::options(req, false, None, 200).await? {
        AudienceOptions::Groups(rows) => rows.into_iter().map(|r| (r.id, r.label)).collect(),
        _ => Vec::new(),
    };
    let prefix = base(&req.actor);
    let items = drafts
        .iter()
        .map(|d| {
            let groups: Vec<&(Uuid, String)> = classes.iter().filter(|(id, _)| d.content.selection.group_ids().contains(id)).collect();
            let audience = if groups.is_empty() {
                tr.t(&format!("inbox-drafts-audience-{}", d.content.selection.mode().replace('_', "-")))
            } else {
                groups.iter().map(|g| g.1.as_str()).collect::<Vec<_>>().join("، ")
            };
            let text = excerpt(tr, d);
            let href = format!("{prefix}/drafts/{}", d.id);
            Item {
                cut: false,
                id: d.id,
                views: Vec::new(),
                filters: groups.iter().map(|(id, label)| ("group", id.to_string(), label.clone())).collect(),
                search: format!("{} {audience}", d.content.body),
                sort: vec![("text", text.clone())],
                amount: 0,
                row: Row {
                    name: text.clone(),
                    href: href.clone(),
                    cells: vec![Cell::plain(text), Cell::plain(audience.clone())],
                    second: audience,
                    actions: RowActions { button: None, items: vec![RowAction::link("pencil", tr.t("inbox-drafts-open"), href)] },
                    ..Row::default()
                },
            }
        })
        .collect();
    let mut items: Vec<Item> = items;
    crate::queue::mark_cut(&mut items, cut);
    Ok((items, drafts))
}

pub(crate) async fn answer(req: &Request<'_>, tr: Translator, q: &HashMap<String, String>) -> Result<serde_json::Value, Refusal> {
    let (items, drafts) = load(req, tr).await?;
    let state = ListState::parse(DEF, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    Ok(queue::answer(&state, &spec(tr, String::new()), &items, q, |id| {
        let draft = drafts.iter().find(|d| d.id == id)?;
        let item = items.iter().find(|i| i.id == id)?;
        let mut row = crate::api::inbox::draft_json(draft);
        row["label"] = serde_json::json!(item.row.name);
        row["audience"] = serde_json::json!(item.row.second);
        Some(row)
    }))
}

/// The list of this state.
pub(super) fn view(req: &Request<'_>, tr: Translator, pairs: &[(String, String)], items: &[Item]) -> DataView {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = ListState::parse(DEF, pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let prefix = format!("{}/drafts", base(&req.actor));
    let mut list = queue::data_view(tr, &fmt, &state, &spec(tr, prefix.clone()), items);
    list.bulk = vec![Bulk { icon: "send".into(), label: tr.t("inbox-drafts-publish"), action: format!("{prefix}/publish-selected"), same_tab: true }];
    list
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !composer(&req.actor) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = load(&req, tr).await.map_err(|e| problem(&auth, e))?;
    queue::print(req, &auth, services, form, &state, &spec(tr, String::new()), &items).await
}

struct Ready {
    text: String,
    reach: String,
    /// `id:revision:digest:command`, empty when this one cannot be sent.
    value: String,
}

#[derive(Template)]
#[template(path = "inbox/drafts_publish.html")]
struct ConfirmPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    base: String,
    drafts: Vec<Ready>,
    ready: usize,
}

/// The confirmation: what each chosen draft says and how many it reaches. Nothing is sent here.
async fn confirm(auth: Auth, State(cfg): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !composer(&req.actor) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // Nothing chosen publishes nothing: back to the list, which says why.
    let Some(ids) = queue::action_selection(&form) else {
        return Ok(no_store(see_other(&format!("{}/drafts?none=1", base(&req.actor)))));
    };
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let title = tr0.t("inbox-drafts-confirm-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let (items, drafts) = load(&req, tr).await.map_err(|e| problem(&auth, e))?;
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut out = Vec::new();
    for item in queue::chosen(&state, &items, ids.as_deref()).into_iter().take(MAX_BULK) {
        let Some(d) = drafts.iter().find(|d| d.id == item.id) else { continue };
        let preview = match inbox::preview(&req, d.id).await {
            // A selected pupil nobody can be reached for needs the draft's own confirmation (FR-030).
            // Nor can one that reaches nobody be sent at all (FR-037).
            Ok(p) if p.recipient_count > 0 && p.pupils.iter().all(|x| !x.flagged()) => Some(p),
            Ok(_) | Err(Refusal::Invalid | Refusal::GroupUnavailable) => None,
            Err(e) => return Err(problem(&auth, e)),
        };
        out.push(match preview {
            Some(p) => Ready {
                text: excerpt(tr, d),
                reach: tr.t_args("inbox-preview-count", &Args::new().str("count", fmt.digits(&p.recipient_count.to_string()))),
                value: format!("{}:{}:{}:{}", d.id, p.draft_revision, p.audience_digest, uuid_v7((cfg.now_ms)())),
            },
            None => Ready { text: excerpt(tr, d), reach: tr.t("inbox-drafts-not-ready"), value: String::new() },
        });
    }
    let prefix = format!("{}/drafts", base(&req.actor));
    let ready = out.iter().filter(|d| !d.value.is_empty()).count();
    let page = ConfirmPage { layout, tr, shell, title, no_actions: Vec::new(), base: prefix, drafts: out, ready };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// Publishes what was confirmed, one transaction each: a draft that changed since, or whose audience
/// did, stays a draft.
async fn publish_confirmed(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let (mut sent, mut asked) = (0, 0);
    let mut to = String::new();
    let mut announcements = Vec::new();
    for value in form.all("draft").into_iter().take(MAX_BULK) {
        let parts: Vec<&str> = value.split(':').collect();
        let [id, revision, digest, command] = parts.as_slice() else { continue };
        let (Ok(id), Ok(revision), Ok(command)) = (Uuid::parse_str(id), revision.parse::<i32>(), Uuid::parse_str(command)) else { continue };
        let req = auth.begin(&mut conn).await?;
        if !composer(&req.actor) {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        to = format!("{}/drafts", base(&req.actor));
        asked += 1;
        match inbox::publish_confirmed(&req, id, revision, digest, command, false).await {
            Ok(n) => {
                let school = req.actor.school_id;
                let intents = inbox::dispatch::publication_intents(&req, n.id).await.map_err(|e| auth.internal(e))?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                announcements.push((school, intents));
                sent += 1;
            }
            Err(Refusal::Db(e)) => return Err(auth.internal(e)),
            Err(_) => req.rollback().await.map_err(|e| auth.internal(e))?,
        }
    }
    drop(conn);
    for (school, intents) in announcements {
        delivery::announce_all(queue.as_ref().map(|q| &q.0), school, intents).await;
    }
    if asked == 0 {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    Ok(no_store(see_other(&format!("{to}?sent={sent}&of={asked}"))))
}

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{BASE}/drafts/print"), post(print))
        .route(&format!("{BASE}/drafts/publish-selected"), post(confirm))
        .route(&format!("{BASE}/drafts/publish-confirmed"), post(publish_confirmed))
}
