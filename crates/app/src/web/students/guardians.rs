//! The guardian search page and the guardian record, web (feature 002 T059, T098; US2, US4, FR-009,
//! FR-007, FR-008; web-routes.md "Guardians").
//!
//! The record (`GET`/`POST …/guardians/{guardianId}`, `POST …/number`, `POST …/verify`) shows the
//! guardian's details, children with relationship and flags, the number with its masked history and
//! the shared-number notice (all contact data only with `contact_visibility`), a correction form,
//! the desk verification and the link to 001's invitation page. Director and administrator only.
//!
//! `GET /s/{slug}/{role}/guardians?q=&cursor=` for the director and the administrator: guardians by
//! name and, with `contact_visibility`, by the last digits of their number. Each row shows the
//! number of children and, with the same grant, the number (in a left-to-right isolate, through
//! `app.reveal_contact_number`); without the grant the markup holds no number at all. A teacher, a
//! finance officer, a guardian or a student gets the 403 page.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use db::search::GuardianHit;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{FormErrors, allow, chrome, code_text};
use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::render::SchoolFormat;
use crate::ui_forms::Choice;
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{GuardianPage, guardian_directory};
use crate::data_view::{Action as DvAction, Bulk, DvColumn, ListDef, ListState, Row as DvRow, RowActions};
use crate::ui::{Cell, HeaderAction};
use crate::web::{directory_print, listing, no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let one = "/s/{slug}/{role}/guardians/{guardian_id}";
    Router::new()
        .route("/s/{slug}/{role}/guardians", get(index))
        .route("/s/{slug}/{role}/guardians/print", axum::routing::post(print))
        .route("/s/{slug}/{role}/guardians/invite-many", get(invite_all).post(invite_chosen))
        .route(one, get(record_show).post(record_save))
        .route(&format!("{one}/number"), axum::routing::post(number_save))
        .route(&format!("{one}/verify"), axum::routing::post(verify_save))
        .route(&format!("{one}/merge"), get(merge_form).post(merge_save))
}

const VIEWS: [&str; 3] = ["all", "identity", "unverified"];

/// The number's state is contact data, so its view needs `contact_visibility`; the identity's does not.
fn def(contact: bool) -> ListDef<'static> {
    ListDef { views: if contact { &VIEWS } else { &VIEWS[..2] }, filters: &[], aliases: &[] }
}

/// Every guardian matching `q`, up to the print's limit, and whether the caller sees numbers.
// shortcut: reads the search page by page and filters here; a school past a thousand guardians needs
// the view and the offset in `db::search::guardians`.
pub(crate) async fn every_guardian(req: &db::context::Request<'_>, q: &str) -> db::Result<Option<(Vec<GuardianHit>, bool)>> {
    let mut cursor = None;
    let mut out = Vec::new();
    loop {
        let Some(GuardianPage { hits, next, contact }) = guardian_directory(req, q, cursor.as_ref(), Some(db::search::MAX_PAGE_SIZE)).await? else {
            return Ok(None);
        };
        out.extend(hits);
        match next {
            Some(next) if out.len() <= directory_print::MAX_ROWS => cursor = Some(next),
            _ => return Ok(Some((out, contact))),
        }
    }
}

pub(crate) fn unverified(hit: &GuardianHit) -> bool {
    hit.number.as_ref().is_some_and(|n| n.verified_at.is_none())
}

/// Whether a guardian belongs to a view of the list.
pub(crate) fn in_view(hit: &GuardianHit, view: &str) -> bool {
    match view {
        "identity" => !hit.identity_verified,
        "unverified" => unverified(hit),
        _ => true,
    }
}

async fn listing(req: &db::context::Request<'_>, tr: Translator, state: &ListState, hits: &[GuardianHit], contact: bool, writer: &crate::web::conversations::Writer) -> listing::Listing {
    let actor = &req.actor;
    let region = actor.school.phone_region.clone();
    let base = school_path(&actor.school.slug, format_args!("/{}/guardians", actor.role.as_str()));
    let fmt = SchoolFormat::new(&actor.school, tr);
    let views = def(contact)
        .views
        .iter()
        .map(|key| {
            let count = hits.iter().filter(|h| in_view(h, key)).count();
            (*key, tr.t(&format!("guardians-view-{key}")), count as i64)
        })
        .collect();
    let may_invite = crate::page::may(actor, Action::ManageInvitations);
    let invite_href = format!("{base}/invite-many");
    let shown: Vec<&GuardianHit> = hits.iter().filter(|h| in_view(h, &state.view)).collect();
    let people: Vec<uuid::Uuid> = shown.iter().map(|hit| hit.person_id).collect();
    // A failure here only hides the invitation: the list itself is read already.
    let accounts = crate::web::invite::accounts(req, &people).await.unwrap_or_default();
    let rows = shown
        .into_iter()
        .map(|hit| {
            let name = display_name(hit.name_ar.as_deref(), hit.name_latin.as_deref());
            // Opened from the queue of unverified identities, the record offers «توثيق والتالي» (FR-032).
            let href = format!("{base}/{}", hit.guardian_id);
            let href = if state.view == "identity" { crate::page::with_return(&href, &format!("{base}?view=identity")) } else { href };
            let identity = tr.t(if hit.identity_verified { "guardians-identity-verified" } else { "guardians-identity-unverified" });
            let children = tr.t_args("guardians-children-count", &Args::new().num("count", hit.children));
            let mut cells = vec![Cell::plain(name.clone()), Cell::plain(fmt.digits(&hit.children.to_string())), Cell::plain(identity)];
            let mut second = vec![children];
            let mut items = Vec::new();
            if contact {
                match &hit.number {
                    Some(n) => {
                        let number = arabic::digits::localise_digits(&domain::phone::display(&n.number_e164, &region), tr.digits);
                        let verified = n.verified_at.is_some();
                        // First: a long line is cut at its end, and a cut phone number is useless.
                        second.insert(0, format!("\u{2066}{number}\u{2069}"));
                        cells.push(Cell::ltr_text(number));
                        cells.push(Cell::chip(if verified { "present" } else { "unmarked" }, tr.t(if verified { "number-verified" } else { "number-unverified" })));
                        items.push(DvAction::link("phone", tr.t("students-action-call"), format!("tel:{}", n.number_e164)));
                        if !verified {
                            items.push(DvAction::link("shield-check", tr.t("guardians-action-verify"), href.clone()));
                        }
                    }
                    None => cells.extend([Cell::plain("–"), Cell::plain("–")]),
                }
            }
            items.extend(writer.row(hit.person_id, db::conversations::direct::Audience::Guardian));
            let invite = crate::web::invite::offer(actor, tr, accounts.get(&hit.person_id), hit.person_id, Some(domain::Role::Guardian), &base);
            if !accounts.is_empty() {
                cells.push(invite.cell());
            }
            items.extend(invite.items);
            DvRow { id: hit.guardian_id.to_string(), name, href, cells, second: second.join(" · "), actions: RowActions { button: invite.button, items }, day: None, selected: false, ..Default::default() }
        })
        .collect();
    let mut columns = vec![
        listing::column(tr, "name", "ui-col-name", 19),
        listing::column(tr, "children", "guardians-col-children", 11),
        listing::column(tr, "identity", "guardians-col-identity", 19),
    ];
    columns[1].column.numeric = true;
    if contact {
        columns.push(listing::column(tr, "number", "guardians-col-number", 21));
        columns.push(DvColumn { trail: true, ..listing::column(tr, "verified", "guardians-col-phone-verification", 20) });
    }
    if !accounts.is_empty() {
        columns[2].optional = true;
        columns.push(listing::column(tr, "account", "invite-account-column", 19));
    }
    listing::Listing {
        id: "guardians",
        title_key: "guardians-directory-title",
        base,
        search: Some(tr.t(if contact { "guardians-directory-search-label-contact" } else { "guardians-directory-search-label" })),
        views,
        filters: Vec::new(),
        columns,
        rows,
        paged: None,
        empty: tr.t("guardians-directory-empty"),
        bulk: if may_invite { vec![Bulk { icon: "mail".into(), label: tr.t("invite-action"), action: invite_href, same_tab: true }] } else { Vec::new() },
    }
}

/// The people of the guardians a list state (and a selection) shows.
async fn people_of(req: &db::context::Request<'_>, auth: &Auth, pairs: &[(&str, &str)], ids: Option<&[Uuid]>) -> Result<(ListState, Vec<Uuid>), Problem> {
    crate::web::students::common::allow(auth, &req.actor, Action::ManageInvitations)?;
    let q = ListState::parse(def(true), pairs.iter().copied()).q;
    let Some((hits, contact)) = every_guardian(req, &q).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let state = ListState::parse(def(contact), pairs.iter().copied());
    let people = hits.iter().filter(|h| in_view(h, &state.view) && listing::chosen(ids, h.guardian_id)).map(|h| h.person_id).collect();
    Ok((state, people))
}

async fn invite_review(auth: Auth, now_ms: u64, db: &Db, services: &crate::services::Services, pairs: &[(&str, &str)], ids: Option<&[Uuid]>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (state, people) = people_of(&req, &auth, pairs, ids).await?;
    let base = school_path(&req.actor.school.slug, format_args!("/{}/guardians", req.actor.role.as_str()));
    let review = crate::web::invite::plan_review(&req, &auth, &people, &state.href(&base)).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    review.page(&auth, db, services, now_ms).await
}

/// `GET …/guardians/invite-many`: the summary for everyone in the list (057 FR-003, the header action).
async fn invite_all(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    let pairs: Vec<_> = query.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    invite_review(auth, (config.now_ms)(), &db, &services, &pairs, None).await
}

/// `POST …/guardians/invite-many`: the summary for the rows of the selection bar.
async fn invite_chosen(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let ids = if listing::nothing_chosen(&form) { Some(Vec::new()) } else { listing::selection(&form) };
    invite_review(auth, (config.now_ms)(), &db, &services, &listing::posted(&form).collect::<Vec<_>>(), ids.as_deref()).await
}

/// The state and the list of the caller, or the 403 page.
async fn load(req: &db::context::Request<'_>, auth: &Auth, tr: Translator, pairs: &[(&str, &str)]) -> Result<(ListState, listing::Listing), Problem> {
    let q = ListState::parse(def(true), pairs.iter().copied()).q;
    let Some((hits, contact)) = every_guardian(req, &q).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let state = ListState::parse(def(contact), pairs.iter().copied());
    let writer = crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?;
    let list = listing(req, tr, &state, &hits, contact, &writer).await;
    Ok((state, list))
}

async fn index(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let (state, list) = load(&req, &auth, tr, &query.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>()).await?;
    let (tr, layout, shell) = chrome(&req, &auth, &tr.t("guardians-directory-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let data = listing::view_of(list, tr, &fmt, &state);
    let mut actions = Vec::new();
    if crate::page::may(&req.actor, Action::ManageInvitations) && !data.rows.is_empty() {
        // The whole list, narrowed as it is shown.
        let href = state.href(&data.action).replacen(&data.action, &format!("{}/invite-many", data.action), 1);
        actions.push(HeaderAction { icon: "mail".into(), label: tr.t("invite-missing-action"), href });
    }
    listing::respond(&headers, tr, layout, shell, actions, String::new(), None, data)
}

async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    print_form(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_form(auth: Auth, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let (state, list) = load(&req, &auth, tr, &listing::posted(form).collect::<Vec<_>>()).await?;
    listing::print_listing(list, req, &auth, services, tr, &state, form).await
}

// ---------------------------------------------------------------------------------------------
// The guardian record (user story 4; T098)

/// A child on the guardian's record.
pub struct ChildRowView {
    pub name: String,
    pub href: String,
    pub school_number: String,
    pub status: String,
    pub relationship: String,
    pub flags: Vec<(String, String, bool)>,
    pub verified: bool,
    pub verified_label: String,
    pub scheduled: String,
    pub permissions: Option<super::links::ChangeFormView>,
}

/// A past or present number, masked.
pub struct NumberRowView {
    pub text: String,
    pub reason: String,
    pub verified_label: String,
}

pub struct NumberView {
    /// The current number in the school's style; empty when there is none.
    pub number: String,
    pub tel: String,
    pub verified: bool,
    pub verified_label: String,
    pub history: Vec<NumberRowView>,
    pub shared: Vec<String>,
}

/// The number change form and what it was left with.
#[derive(Clone, Debug, Default)]
pub struct NumberForm {
    pub phone: String,
    pub reason: String,
    pub confirm_shared: bool,
    pub errors: FormErrors,
    /// Other guardians who hold the number just entered: the confirmation box is shown.
    pub conflict: Vec<String>,
}

/// The desk verification form.
#[derive(Clone, Debug, Default)]
pub struct VerifyForm {
    pub document: String,
    pub number: bool,
    pub students: Vec<Uuid>,
    pub errors: FormErrors,
}

/// The correction form.
#[derive(Clone, Debug, Default)]
pub struct CorrectionForm {
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
    pub language: String,
    pub errors: FormErrors,
}

pub struct LinkChoice {
    pub student_id: String,
    pub label: String,
    pub checked: bool,
}

#[derive(Template)]
#[template(path = "students/guardian_record.html")]
#[allow(dead_code)]
struct GuardianRecordPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    identity_label: String,
    identity_verified: bool,
    identity_by: String,
    details: Vec<crate::ui::Detail>,
    language_label: String,
    invite: crate::web::invite::Offer,
    children: Vec<ChildRowView>,
    contact: bool,
    write: bool,
    number: NumberView,
    number_input: String,
    can_change_number: bool,
    number_form: NumberForm,
    number_open: bool,
    number_action: String,
    verify_action: String,
    verify_form: VerifyForm,
    verify_open: bool,
    /// Opened from the queue: the form also verifies and goes to the next one.
    queue: bool,
    /// The merge page (FR-026); empty for a caller who may not write and for a merged record.
    merge_href: String,
    /// The record this duplicate was merged into: its name and address.
    merged_into: Option<(String, String)>,
    documents: Vec<Choice>,
    link_choices: Vec<LinkChoice>,
    has_number: bool,
    correct_action: String,
    record_href: String,
    correction: CorrectionForm,
    correction_open: bool,
    inline_correction: bool,
    comms_correction: bool,
    needs_verification: bool,
    languages: Vec<Choice>,
}

/// What a re-rendered record carries: the notice, the problem and the form a refusal left open.
#[derive(Default)]
struct Carry {
    notice: Option<&'static str>,
    problem: Option<String>,
    number: Option<NumberForm>,
    verify: Option<VerifyForm>,
    correction: Option<CorrectionForm>,
    inline_correction: bool,
    comms_correction: bool,
}

fn guardian_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("guardian_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn gender_of(sex: domain::students::Sex) -> i18n::Gender {
    if sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male }
}

/// Whether the record was opened from the queue of unverified identities.
fn in_queue(auth: &Auth, actor: &db::context::Actor) -> bool {
    auth.return_to(&actor.school.slug).is_some_and(|r| r.nav_path.ends_with("/guardians") && r.href.contains("view=identity"))
}

/// The next guardian of the queue after this one, else the first left.
async fn next_in_queue(req: &db::context::Request<'_>, after: Uuid) -> db::Result<Option<Uuid>> {
    let Some((hits, _)) = every_guardian(req, "").await? else { return Ok(None) };
    let at = hits.iter().position(|h| h.guardian_id == after).map_or(0, |i| i + 1);
    let left = |h: &&GuardianHit| h.guardian_id != after && !h.identity_verified;
    Ok(hits.iter().skip(at).find(left).or_else(|| hits.iter().find(left)).map(|h| h.guardian_id))
}

async fn build_record(req: &db::context::Request<'_>, auth: &Auth, guardian_id: Uuid, carry: Carry) -> Result<GuardianRecordPage, Problem> {
    let Some(loaded) = crate::links::load_guardian(req, guardian_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let actor = &req.actor;
    let name = display_name(loaded.row.name_ar.as_deref(), loaded.row.name_latin.as_deref());
    let (tr, layout, shell) = chrome(req, auth, &name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let region = actor.school.phone_region.as_str();
    let base = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));

    let identity_by = loaded
        .row
        .identity
        .as_ref()
        .map(|s| {
            let by = display_name(s.verified_by_name_ar.as_deref(), s.verified_by_name_latin.as_deref());
            let document = domain::students::VerificationDocument::parse(&s.document).map(|d| tr.t(d.message_key())).unwrap_or_default();
            tr.t_args("guardians-verified-by", &Args::new().str("document", document).str("name", by))
        })
        .unwrap_or_default();

    let mut details = Vec::new();
    if let Some(latin) = loaded.row.name_latin.as_ref().filter(|_| loaded.row.name_ar.is_some()) {
        details.push(crate::ui::Detail { label: tr.t("field-name-latin"), value: latin.clone(), ltr: true });
    }
    details.push(crate::ui::Detail {
        label: tr.t("guardians-detail-language"),
        value: tr.t(&format!("contact-language-{}", loaded.row.contact_language.as_str())),
        ltr: false,
    });
    if loaded.contact {
        details.push(crate::ui::Detail { label: tr.t("guardians-detail-email"), value: loaded.row.email.clone().unwrap_or_else(|| tr.t("guardians-detail-none")), ltr: true });
    }
    details.push(crate::ui::Detail {
        label: tr.t("students-detail-account"),
        value: match &loaded.row.account {
            None => tr.t("students-account-none"),
            Some(a) => tr.t(match a.status.as_str() {
                "active" => "status-active",
                "invited" => "status-invited",
                _ => "status-ended",
            }),
        },
        ltr: false,
    });

    let today = crate::students::today(req).await.map_err(|e| auth.internal(e))?;
    let children: Vec<ChildRowView> = loaded
        .children
        .iter()
        .map(|c| {
            let gender = gender_of(c.sex);
            let status = domain::students::StudentStatus::parse(&c.status).map_or_else(String::new, |s| crate::students::status_word(tr, s, c.sex));
            let scheduled = loaded
                .scheduled
                .iter()
                .find(|s| s.student_id == c.student_id)
                .map(|s| crate::links::effect_line(tr, &fmt, s, &c.relationship, c.sex))
                .unwrap_or_default();
            let yes_no = |on: bool| tr.t(if on { "guardians-flag-yes" } else { "guardians-flag-no" });
            ChildRowView {
                name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
                href: format!("{base}/students/{}", c.student_id),
                school_number: arabic::digits::localise_digits(&c.school_number, tr.digits),
                status,
                relationship: domain::students::Relationship::parse(&c.relationship)
                    .map_or_else(|| tr.t("relationship-other"), |r| tr.t_args(r.message_key(), &Args::new().gender(gender))),
                flags: vec![
                    (tr.t("guardians-flag-attendance"), yes_no(c.receives_attendance), c.receives_attendance),
                    (tr.t("guardians-flag-charges"), yes_no(c.can_see_charges), c.can_see_charges),
                    (tr.t("guardians-flag-payer"), yes_no(c.is_payer), c.is_payer),
                ],
                verified: c.link_verification.is_some(),
                verified_label: tr.t(if c.link_verification.is_some() { "link-verified" } else { "link-unverified" }),
                scheduled,
                permissions: (crate::page::may(actor, Action::WriteStudents)
                    && domain::students::StudentStatus::parse(&c.status).is_some_and(|s| !s.is_archived()))
                    .then(|| super::links::ChangeFormView {
                        uid: format!("gp-{}-", c.student_id.simple()),
                        dialog_id: format!("guardian-permissions-{}", c.student_id.simple()),
                        action: format!("{base}/students/{}/guardians/{guardian_id}/change", c.student_id),
                        title: tr.t("guardians-flags-label"),
                        guardian_page: true,
                        relationships: Vec::new(),
                        relationship: c.relationship.clone(),
                        attendance: c.receives_attendance,
                        charges: c.can_see_charges,
                        payer: c.is_payer,
                        payers: Vec::new(),
                        new_payer: String::new(),
                        effective_on: today.to_string(),
                        reason: String::new(),
                        errors: FormErrors::default(),
                        date_cfg: super::common::date_cfg(actor, tr),
                    }),
            }
        })
        .collect();

    let number = NumberView {
        number: loaded.number.as_ref().map(|n| arabic::digits::localise_digits(&domain::phone::display(&n.number_e164, region), tr.digits)).unwrap_or_default(),
        tel: loaded.number.as_ref().map(|n| n.number_e164.clone()).unwrap_or_default(),
        verified: loaded.number.as_ref().is_some_and(|n| n.verified_at.is_some()),
        verified_label: tr.t(if loaded.number.as_ref().is_some_and(|n| n.verified_at.is_some()) { "number-verified" } else { "number-unverified" }),
        history: loaded
            .number_history
            .iter()
            .map(|n| {
                let from = fmt.date(n.starts_on);
                let text = match n.ends_on {
                    None => tr.t_args("guardians-number-open", &Args::new().str("number", n.masked.clone()).str("from", from)),
                    Some(end) if end > n.starts_on => {
                        tr.t_args("guardians-number-range", &Args::new().str("number", n.masked.clone()).str("from", from).str("to", fmt.date(end)))
                    }
                    Some(_) => tr.t_args("guardians-number-empty", &Args::new().str("number", n.masked.clone()).str("from", from)),
                };
                NumberRowView {
                    text,
                    reason: n.ended_reason.clone().unwrap_or_default(),
                    verified_label: tr.t(if n.verified { "number-verified" } else { "number-unverified" }),
                }
            })
            .collect(),
        shared: loaded.shared_with.iter().map(|m| display_name(m.name_ar.as_deref(), m.name_latin.as_deref())).collect(),
    };

    let number_open = carry.number.is_some();
    let number_form = carry.number.unwrap_or_default();
    let number_input = if number_open { number_form.phone.clone() } else { number.number.clone() };
    let queue = in_queue(auth, actor) && loaded.row.identity.is_none();
    let verify_open = carry.verify.is_some() || queue;
    let verify_form = carry.verify.unwrap_or_else(|| VerifyForm { number: loaded.contact && loaded.number.is_some(), ..VerifyForm::default() });
    let correction_open = carry.correction.is_some();
    let correction = carry.correction.unwrap_or_else(|| CorrectionForm {
        name_ar: loaded.row.name_ar.clone().unwrap_or_default(),
        name_latin: loaded.row.name_latin.clone().unwrap_or_default(),
        email: loaded.row.email.clone().unwrap_or_default(),
        language: loaded.row.contact_language.as_str().to_string(),
        errors: FormErrors::default(),
    });
    let link_choices = loaded
        .children
        .iter()
        .map(|c| LinkChoice {
            student_id: c.student_id.to_string(),
            label: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
            checked: verify_form.students.is_empty() || verify_form.students.contains(&c.student_id),
        })
        .collect();
    let root = format!("{base}/guardians/{guardian_id}");
    let needs_verification = loaded.row.identity.is_none()
        || loaded.children.iter().any(|c| c.link_verification.is_none())
        || (loaded.contact && loaded.number.as_ref().is_some_and(|n| n.verified_at.is_none()));
    Ok(GuardianRecordPage {
        layout,
        tr,
        shell,
        title: name,
        no_actions: crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?.header(loaded.row.person_id, db::conversations::direct::Audience::Guardian).into_iter().collect(),
        back_href: auth.return_to(&actor.school.slug).map_or_else(|| format!("{base}/guardians"), |r| r.href),
        queue,
        merge_href: if loaded.write && loaded.row.merged_into.is_none() { format!("{root}/merge") } else { String::new() },
        merged_into: loaded.row.merged_into.as_ref().map(|(id, ar, latin)| (display_name(ar.as_deref(), latin.as_deref()), format!("{base}/guardians/{id}"))),
        notice: carry.notice.map(|k| tr.t(k)),
        problem: carry.problem,
        identity_verified: loaded.row.identity.is_some(),
        identity_label: tr.t(if loaded.row.identity.is_some() { "guardians-identity-verified" } else { "guardians-identity-unverified" }),
        identity_by,
        details,
        language_label: tr.t(&format!("contact-language-{}", loaded.row.contact_language.as_str())),
        invite: crate::web::invite::offer_for(req, tr, loaded.row.person_id, Some(domain::Role::Guardian), &format!("{base}/guardians/{guardian_id}")).await.map_err(|e| auth.internal(e))?,
        children,
        contact: loaded.contact,
        write: loaded.write,
        number,
        number_input,
        can_change_number: crate::page::may(actor, domain::Action::ChangeContactNumber),
        number_form,
        number_open,
        number_action: format!("{root}/number"),
        verify_action: match auth.return_to(&actor.school.slug).filter(|_| queue) {
            Some(list) => crate::page::with_return(&format!("{root}/verify"), &list.href),
            None => format!("{root}/verify"),
        },
        verify_form,
        verify_open,
        documents: super::common::document_choices(tr),
        link_choices,
        has_number: loaded.number.is_some(),
        correct_action: root.clone(),
        record_href: root,
        correction,
        correction_open,
        inline_correction: carry.inline_correction,
        comms_correction: carry.comms_correction,
        needs_verification,
        languages: super::common::language_choices(tr),
    })
}

fn notice_key(name: &str) -> Option<&'static str> {
    match name {
        "guardians-saved" => Some("guardians-saved"),
        "links-changed" => Some("links-changed"),
        "links-changed-scheduled" => Some("links-changed-scheduled"),
        "guardians-number-changed" => Some("guardians-number-changed"),
        "guardians-number-unchanged" => Some("guardians-number-unchanged"),
        "guardians-verified" => Some("guardians-verified"),
        "guardians-merged" => Some("guardians-merged"),
        "guardians-verified-next" => Some("guardians-verified-next"),
        _ => None,
    }
}

async fn record_show(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::SearchGuardians)?;
    let carry = Carry { notice: query.get("notice").and_then(|n| notice_key(n)), ..Carry::default() };
    let page = build_record(&req, &auth, guardian_id, carry).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

/// `POST …/guardians/{guardianId}`: correct the name, the language, the email and, inline from the
/// communication card, the phone number (with its required reason and shared-number confirmation).
async fn record_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let inline_mode = f.get("inline");
    let can_contact = crate::page::may(&req.actor, Action::ChangeContactNumber);
    if inline_mode.is_some() && (f.get("email").is_some() || f.get("phone").is_some()) && !can_contact {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let with_email = f.get("email").is_some() && can_contact;
    let input = crate::links::GuardianInput {
        name_ar: f.get("name_ar").map(|_| f.text("name_ar")),
        name_latin: f.get("name_latin").map(|_| f.text("name_latin")),
        email: with_email.then(|| f.text("email")),
        contact_language: f.optional("language"),
    };
    let form = CorrectionForm { name_ar: f.text("name_ar"), name_latin: f.text("name_latin"), email: f.text("email"), language: f.text("language"), errors: FormErrors::default() };
    let phone_changed = f.get("phone").is_some() && f.text("phone").trim() != f.text("phone_was").trim();
    let outcome = crate::links::update_guardian(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))?;
    let (errors, problem, status) = match outcome {
        crate::links::GuardianUpdateOutcome::Saved(_) => {
            if phone_changed {
                let nform = NumberForm { phone: f.text("phone"), reason: f.text("reason"), confirm_shared: f.get("confirm_phone").is_some(), ..NumberForm::default() };
                use crate::links::NumberOutcome as N;
                match crate::links::change_number(&req, guardian_id, &nform.phone, &nform.reason, nform.confirm_shared, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
                    N::Changed | N::Unchanged => {
                        let notice = "guardians-number-changed";
                        let actor = req.actor.clone();
                        req.commit().await.map_err(|e| auth.internal(e))?;
                        return Ok(see_other(&school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}?notice={notice}", actor.role.as_str()))));
                    }
                    N::Forbidden => return Err(auth.problem(ProblemCode::Forbidden)),
                    N::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
                    N::Invalid(errors) => {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        let req = auth.begin(&mut conn).await?;
                        let carry = Carry {
                            number: Some(NumberForm { errors: FormErrors::from_errors(&errors, tr), ..nform }),
                            correction: Some(form),
                            comms_correction: true,
                            ..Carry::default()
                        };
                        let page = build_record(&req, &auth, guardian_id, carry).await?;
                        return Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?));
                    }
                    N::Conflict(matches) => {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        let req = auth.begin(&mut conn).await?;
                        let carry = Carry {
                            number: Some(NumberForm {
                                conflict: matches.iter().map(|m| display_name(m.name_ar.as_deref(), m.name_latin.as_deref())).collect(),
                                ..nform
                            }),
                            correction: Some(form),
                            comms_correction: true,
                            ..Carry::default()
                        };
                        let page = build_record(&req, &auth, guardian_id, carry).await?;
                        return Ok(no_store(render(StatusCode::CONFLICT, &page, &HeaderMap::new())?));
                    }
                }
            }
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}?notice=guardians-saved", actor.role.as_str()))));
        }
        crate::links::GuardianUpdateOutcome::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        crate::links::GuardianUpdateOutcome::Forbidden => return Err(auth.problem(ProblemCode::Forbidden)),
        crate::links::GuardianUpdateOutcome::Invalid(errors) => (FormErrors::from_errors(&errors, tr), None, StatusCode::UNPROCESSABLE_ENTITY),
        crate::links::GuardianUpdateOutcome::Problem(code) => (FormErrors::default(), Some(code_text(code, tr)), code.status()),
    };
    let carry = Carry {
        problem,
        correction: Some(CorrectionForm { errors, ..form }),
        inline_correction: inline_mode == Some("1"),
        comms_correction: inline_mode == Some("comms"),
        ..Carry::default()
    };
    let page = build_record(&req, &auth, guardian_id, carry).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// `POST …/guardians/{guardianId}/number`: change the registered number (needs `contact_visibility`).
async fn number_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let form = NumberForm { phone: f.text("phone"), reason: f.text("reason"), confirm_shared: f.get("confirm_phone").is_some(), ..NumberForm::default() };
    let outcome = crate::links::change_number(&req, guardian_id, &form.phone, &form.reason, form.confirm_shared, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    use crate::links::NumberOutcome as N;
    let (carry_form, status) = match outcome {
        N::Changed | N::Unchanged => {
            let notice = if matches!(outcome, N::Changed) { "guardians-number-changed" } else { "guardians-number-unchanged" };
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}?notice={notice}", actor.role.as_str()))));
        }
        N::Forbidden => return Err(auth.problem(ProblemCode::Forbidden)),
        N::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        N::Invalid(errors) => (NumberForm { errors: FormErrors::from_errors(&errors, tr), ..form }, StatusCode::UNPROCESSABLE_ENTITY),
        N::Conflict(matches) => (
            NumberForm {
                conflict: matches.iter().map(|m| display_name(m.name_ar.as_deref(), m.name_latin.as_deref())).collect(),
                ..form
            },
            StatusCode::CONFLICT,
        ),
    };
    let carry = Carry { number: Some(carry_form), ..Carry::default() };
    let page = build_record(&req, &auth, guardian_id, carry).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// `POST …/guardians/{guardianId}/verify`: the desk verification. The identity is always stamped,
/// with the chosen links and, with `contact_visibility`, the number.
async fn verify_save(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::VerifyDeskIdentity)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let students: Vec<Uuid> = f.all("student_id").iter().filter_map(|v| Uuid::parse_str(v).ok()).collect();
    let input = crate::links::VerifyInput {
        document: f.text("document"),
        // The number tick is on the form only with contact_visibility; without it nothing is asked.
        verify_number: if crate::page::may(&req.actor, Action::ChangeContactNumber) { Some(f.get("verify_number").is_some()) } else { None },
        student_ids: Some(students.clone()),
    };
    let outcome = crate::links::verify(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))?;
    let form = VerifyForm { document: input.document.clone(), number: f.get("verify_number").is_some(), students, errors: FormErrors::default() };
    let (errors, status) = match outcome {
        crate::links::VerifyOutcome::Verified(_) => {
            let actor = req.actor.clone();
            if let Some(list) = auth.return_to(&actor.school.slug).filter(|_| f.get("next").is_some()) {
                let next = next_in_queue(&req, guardian_id).await.map_err(|e| auth.internal(e))?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(see_other(&match next {
                    Some(id) => crate::page::with_return(&school_path(&actor.school.slug, format_args!("/{}/guardians/{id}?notice=guardians-verified-next", actor.role.as_str())), &list.href),
                    None => list.href,
                }));
            }
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}?notice=guardians-verified", actor.role.as_str()))));
        }
        crate::links::VerifyOutcome::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        crate::links::VerifyOutcome::Forbidden => return Err(auth.problem(ProblemCode::Forbidden)),
        crate::links::VerifyOutcome::Invalid(errors) => (FormErrors::from_errors(&errors, tr), StatusCode::UNPROCESSABLE_ENTITY),
    };
    let carry = Carry { verify: Some(VerifyForm { errors, ..form }), ..Carry::default() };
    let page = build_record(&req, &auth, guardian_id, carry).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Merge a duplicate (FR-026)

/// Another record of the school that could be the one to keep.
pub struct KeepChoice {
    pub name: String,
    pub children: String,
    pub href: String,
}

pub struct MergeChildView {
    pub name: String,
    pub relationship: String,
    /// The flags that move with the link, or what happens to a pupil both are linked to.
    pub note: String,
}

/// The review: what moves, what stays and what else changes.
pub struct MergeView {
    pub keep_id: String,
    pub keep_name: String,
    pub children: Vec<MergeChildView>,
    /// What the office must know, one line each: the account, the invitation, what is still owed.
    pub warnings: Vec<String>,
    /// A shared pupil has flags the kept record lacks: whether to unite them must be said.
    pub ask_unite: bool,
    pub unite: Vec<Choice>,
}

#[derive(Template)]
#[template(path = "students/guardian_merge.html")]
struct MergePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    q: String,
    searched: bool,
    choices: Vec<KeepChoice>,
    review: Option<MergeView>,
    reason: String,
    unite_flags: String,
    verified: bool,
    documents: Vec<Choice>,
    document: String,
    errors: FormErrors,
}

/// What a refused merge shows again.
#[derive(Default)]
struct MergeAgain {
    input: crate::links::MergeInput,
    errors: FormErrors,
    problem: Option<String>,
}

async fn merge_page(req: &db::context::Request<'_>, auth: &Auth, guardian_id: Uuid, q: &str, keep: Option<Uuid>, again: MergeAgain) -> Result<MergePage, Problem> {
    let actor = &req.actor;
    let row = db::guardians::get(&req.tx, guardian_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = crate::page::translator_for_actor(actor);
    let title = tr.t_args("guardians-merge-title", &Args::new().str("name", display_name(row.name_ar.as_deref(), row.name_latin.as_deref())));
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let root = school_path(&actor.school.slug, format_args!("/{}/guardians/{guardian_id}", actor.role.as_str()));
    if row.merged_into.is_some() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let found = db::guardians::candidates(&req.tx, q, actor.school.today, 10).await.map_err(|e| auth.internal(e))?;
    let choices = found
        .iter()
        .filter_map(|c| {
            let id = c.guardian_id.filter(|id| *id != guardian_id)?;
            Some(KeepChoice {
                name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
                children: super::common::children_line(tr, &c.children_names, c.children),
                href: format!("{root}/merge?into={id}"),
            })
        })
        .collect();
    let review = match keep {
        None => None,
        Some(keep) => crate::links::merge_review(req, guardian_id, keep).await.map_err(|e| auth.internal(e))?,
    };
    let review = review.map(|r| {
        let keep_name = display_name(r.keep.name_ar.as_deref(), r.keep.name_latin.as_deref());
        let mut warnings = Vec::new();
        if r.duplicate_has_account {
            warnings.push(tr.t("guardians-merge-account"));
        }
        if r.pending_invitation {
            warnings.push(tr.t("guardians-merge-invitation"));
        }
        if r.outstanding > 0 {
            let amount = crate::web::finance::Money::of(actor, tr).show(r.outstanding);
            warnings.push(tr.t_args("guardians-merge-balance", &Args::new().str("amount", amount)));
        }
        MergeView {
            keep_id: r.keep.guardian_id.to_string(),
            keep_name,
            ask_unite: r.children.iter().any(|c| c.flags_differ),
            unite: vec![Choice::new("1", tr.t("guardians-merge-unite-yes")), Choice::new("0", tr.t("guardians-merge-unite-no"))],
            warnings,
            children: r
                .children
                .iter()
                .map(|c| MergeChildView {
                    name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
                    relationship: tr.t(c.relationship.message_key()),
                    note: if c.shared {
                        tr.t("guardians-merge-shared")
                    } else {
                        [(c.receives_attendance, "guardians-flag-attendance"), (c.can_see_charges, "guardians-flag-charges"), (c.is_payer, "guardians-flag-payer")]
                            .iter()
                            .filter(|(on, _)| *on)
                            .map(|(_, key)| tr.t(key))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    },
                })
                .collect(),
        }
    });
    Ok(MergePage {
        layout,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: root.clone(),
        problem: again.problem,
        action: format!("{root}/merge"),
        q: q.to_string(),
        searched: !q.trim().is_empty(),
        choices,
        review,
        reason: again.input.reason,
        unite_flags: again.input.unite_flags.map(|on| if on { "1" } else { "0" }.to_string()).unwrap_or_default(),
        verified: !again.input.verification.is_empty(),
        documents: super::common::document_choices(tr),
        document: again.input.verification,
        errors: again.errors,
        tr,
    })
}

/// `GET …/guardians/{guardianId}/merge?q=&into=`: find the record to keep, then review.
async fn merge_form(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let keep = query.get("into").and_then(|id| Uuid::parse_str(id).ok());
    let page = merge_page(&req, &auth, guardian_id, query.get("q").map_or("", String::as_str), keep, MergeAgain::default()).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn merge_save(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let input = crate::links::MergeInput {
        into: Uuid::parse_str(&f.text("into_guardian_id")).ok(),
        reason: f.text("reason"),
        unite_flags: match f.text("unite_flags").as_str() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        },
        // A ticked box with no document chosen is refused next to the documents.
        verification: if f.get("verified").is_some() { f.optional("document").unwrap_or_else(|| "-".into()) } else { String::new() },
    };
    let outcome = crate::links::merge_guardian(&req, guardian_id, &input).await.map_err(|e| auth.internal(e))?;
    use crate::links::MergeOutcome as M;
    let (errors, problem, status) = match outcome {
        M::Merged { into, .. } => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&school_path(&actor.school.slug, format_args!("/{}/guardians/{into}?notice=guardians-merged", actor.role.as_str()))));
        }
        M::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        M::Invalid(errors) => (FormErrors::from_errors(&errors, tr), None, StatusCode::UNPROCESSABLE_ENTITY),
        M::Problem(code) => (FormErrors::default(), Some(code_text(code, tr)), code.status()),
    };
    req.rollback().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let keep = input.into;
    let page = merge_page(&req, &auth, guardian_id, "", keep, MergeAgain { input, errors, problem }).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}
