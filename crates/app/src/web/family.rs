//! Guardian and student homes, web (feature 001 T060; FR-015, FR-016; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/guardian/` is the child chooser: the children the guardian is linked to today,
//! nobody else's. `GET /s/{slug}/guardian/child/{studentId}` is one child's page; the access policy
//! asks the family `RelationshipProvider` before anything of the child is read, and a child who is
//! not linked answers 403 (quickstart V3). `GET /s/{slug}/student/` shows the student's own record
//! and the sections of the student's home, and nothing about anyone else.
//!
//! `GET /s/{slug}/student/profile` is the student's own record (feature 002 T060): their name, school
//! ID, date of birth and status, and nothing about any guardian. The profile block of both pages is
//! 002's partial `students/_child_profile.html`; a child who is no longer enrolled is shown with the
//! chip «غير مسجّل» and their history only.
//!
//! Both homes are served from `web::home` (which owns `/s/{slug}/{role}/`) through [`guardian_home`]
//! and [`student_home`]; the child page's route is here. The shared decisions are in
//! `crate::family`, which the JSON API uses too.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::family::{Child, Own, Refusal};
use crate::homes::sections;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, home_path, layout_for_actor, may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::students::status_word;
use crate::ui::{Detail, HeaderAction};
use crate::web::home::{Section, fill_notices, recent_notices, section_views};
use crate::web::{no_store, render};

pub mod attendance;
pub mod schedule;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/child/{student_id}", get(child))
        .merge(schedule::routes())
        .merge(attendance::routes())
        .route("/s/{slug}/{role}/profile", get(student_profile))
}

/// Whether a student is in current enrolment: `applicant` and `enrolled`. The others are shown with
/// the chip «غير مسجّل» and their history only.
fn is_current(status: domain::students::StudentStatus) -> bool {
    matches!(status, domain::students::StudentStatus::Applicant | domain::students::StudentStatus::Enrolled)
}

/// The status chip of a family view: the status word while enrolled, «غير مسجّل» after.
fn status_chip(tr: Translator, status: domain::students::StudentStatus, sex: domain::students::Sex) -> String {
    if is_current(status) { status_word(tr, status, sex) } else { tr.t("family-not-enrolled") }
}

fn gender_of(female: bool) -> i18n::Gender {
    if female { i18n::Gender::Female } else { i18n::Gender::Male }
}

/// One row of the chooser.
pub struct ChildRow {
    pub name: String,
    pub secondary: String,
    pub href: String,
    pub status: String,
}

#[derive(Template)]
#[template(path = "homes/guardian.html")]
#[allow(dead_code)]
struct GuardianHome {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    children_title: String,
    empty: String,
    children: Vec<ChildRow>,
    notices: Option<Section>,
}

#[derive(Template)]
#[template(path = "homes/student.html")]
#[allow(dead_code)]
struct StudentHome {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    record_title: String,
    details: Vec<Detail>,
    sections: Vec<Section>,
    areas: Vec<crate::web::home::AreaView>,
    /// Read by `homes/_sections.html`; a student's home has no enrolment queue.
    queue: Vec<crate::web::students::directory::Row>,
    queue_href: String,
}

#[derive(Template)]
#[template(path = "family/child.html")]
#[allow(dead_code)]
struct ChildPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    school_number: String,
    status_label: String,
    relationship: String,
    profile_title: String,
    details: Vec<Detail>,
    /// A student who is no longer enrolled: the profile and the history, nothing current.
    history_only: bool,
    history_note: String,
    /// The child's week (feature 003 US6): a link to `…/child/{id}/schedule`.
    schedule_title: String,
    schedule_open: String,
    schedule_href: String,
    show_attendance: bool,
    attendance_title: String,
    attendance_empty: String,
    notices_title: String,
    notices_empty: String,
    show_statement: bool,
    statement_title: String,
    statement_empty: String,
}

/// The guardian's home: the child chooser. The request is committed here.
pub async fn guardian_home(auth: &Auth, req: Request<'_>) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
    let linked = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let tr = translator_for_actor(&actor);
    let notice_rows = recent_notices(&req, tr).await.map_err(|e| crate::inbox::problem(auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let nav_children = nav_children(&linked);
    let children = linked
        .iter()
        .map(|c| {
            let relationship = domain::students::Relationship::parse(&c.relationship)
                .map_or("relationship-other", |r| r.message_key());
            ChildRow {
                name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
                secondary: tr.t_args(relationship, &Args::new().gender(gender_of(c.sex.is_female()))),
                href: format!("{}child/{}", home_path(&actor.school.slug, actor.role), c.student_id),
                status: domain::students::StudentStatus::parse(&c.status)
                    .map(|s| status_chip(tr, s, c.sex))
                    .unwrap_or_default(),
            }
        })
        .collect();
    let mut notices = if may(&actor, domain::Action::ViewInbox) {
        section_views(&[crate::homes::SectionDef {
            id: "notices",
            title_key: "section-notices",
            empty_key: "empty-notices",
        }], tr)
    } else {
        Vec::new()
    };
    fill_notices(&mut notices, notice_rows, &actor, tr);
    let page = GuardianHome {
        layout: layout_for_actor(&actor, tr, tr.t("home-title")),
        tr,
        shell: Shell::new(&actor, tr, &memberships).with_children(&actor, &nav_children).at(&auth.path),
        title: tr.t("home-title"),
        actions: Vec::new(),
        children_title: tr.t("section-child-chooser"),
        empty: tr.t("empty-child-chooser"),
        children,
        notices: notices.pop(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The linked children as the navigation lists them.
fn nav_children(linked: &[db::relationships::LinkedChild]) -> Vec<crate::nav::Child> {
    linked
        .iter()
        .map(|c| crate::nav::Child { student_id: c.student_id, name: display_name(c.name_ar.as_deref(), c.name_latin.as_deref()) })
        .collect()
}

/// The details list of a student record, for the family pages.
fn details(tr: Translator, _fmt: &SchoolFormat, record: &db::students::Record, birth_sex: bool) -> Vec<Detail> {
    let mut rows = vec![Detail {
        label: tr.t("students-detail-school-number"),
        value: arabic::digits::localise_digits(&record.school_number, tr.digits),
        ltr: true,
    }];
    if let Some(name) = record.name_ar.as_deref() {
        rows.push(Detail { label: tr.t("students-detail-name"), value: name.to_string(), ltr: false });
    }
    if let Some(latin) = record.name_latin.as_deref() {
        rows.push(Detail { label: tr.t("students-detail-latin"), value: latin.to_string(), ltr: true });
    }
    if birth_sex {
        rows.push(Detail {
            label: tr.t("students-detail-sex"),
            value: tr.t(&format!("sex-{}", record.sex.as_str())),
            ltr: false,
        });
        rows.push(Detail {
            label: tr.t("students-detail-dob"),
            value: crate::web::students::common::day(record.date_of_birth, tr),
            ltr: true,
        });
    }
    let since_iso = arabic::bidi::lrm_after_digit_groups(&crate::web::students::common::day(record.status_since, tr));
    rows.push(Detail {
        label: tr.t("students-detail-status"),
        value: format!(
            "{} · {}",
            status_word(tr, record.status, record.sex),
            tr.t_args("students-status-since", &Args::new().str("date", since_iso))
        ),
        ltr: false,
    });
    rows
}

/// The student's home: their own record and the sections of the role. The request is committed here.
pub async fn student_home(auth: &Auth, req: Request<'_>) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    let own = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))?;
    // Today's classes (feature 003 T115): the student's own sessions only.
    let schedule_home = crate::schedule::home_data(&req).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let tr = translator_for_actor(&actor);
    let notices = recent_notices(&req, tr).await.map_err(|e| crate::inbox::problem(auth, e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let fmt = SchoolFormat::new(&actor.school, tr);
    let details = match &own {
        Some(Own { record, birth_sex, .. }) => details(tr, &fmt, record, *birth_sex),
        None => Vec::new(),
    };
    let mut home_sections = section_views(&sections(actor.role, &actor.permissions), tr);
    crate::web::home::fill_schedule(&mut home_sections, &schedule_home, &actor, tr);
    fill_notices(&mut home_sections, notices, &actor, tr);
    let page = StudentHome {
        layout: layout_for_actor(&actor, tr, tr.t("home-title")),
        tr,
        shell: Shell::new(&actor, tr, &memberships).at(&auth.path),
        title: tr.t("home-title"),
        actions: Vec::new(),
        record_title: tr.t("student-record-title"),
        details,
        sections: home_sections,
        areas: Vec::new(),
        queue: Vec::new(),
        queue_href: String::new(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn child(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = params
        .get("student_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::family::load_child(&req, student_id).await.map_err(|e| auth.internal(e))?;
    let Child { record, birth_sex, statement, attendance, relationship, .. } = match loaded {
        Ok(child) => child,
        Err(Refusal::Forbidden) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(Refusal::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
    };
    let actor = req.actor.clone();
    // The guardian's navigation lists every linked child, not only this one.
    let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
    let linked = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let relationship_word = relationship
        .as_ref()
        .and_then(|c| domain::students::Relationship::parse(&c.relationship))
        .map(|r| tr.t_args(r.message_key(), &Args::new().gender(gender_of(record.sex.is_female()))))
        .unwrap_or_default();
    let history_only = !is_current(record.status);
    let page = ChildPage {
        layout: layout_for_actor(&actor, tr, &name),
        tr,
        shell: Shell::new(&actor, tr, &memberships).with_children(&actor, &nav_children(&linked)).at(&auth.path),
        title: name,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("action-back"),
        school_number: arabic::digits::localise_digits(&record.school_number, tr.digits),
        status_label: status_chip(tr, record.status, record.sex),
        relationship: relationship_word,
        profile_title: tr.t("family-profile-title"),
        details: details(tr, &SchoolFormat::new(&actor.school, tr), &record, birth_sex),
        history_only,
        history_note: tr.t("family-child-history-only"),
        schedule_title: tr.t("schedule-family-title"),
        schedule_open: tr.t("schedule-week-link"),
        schedule_href: format!("{}child/{}/schedule", home_path(&actor.school.slug, actor.role), student_id),
        show_attendance: attendance && !history_only,
        attendance_title: tr.t("section-child-attendance"),
        attendance_empty: tr.t("empty-child-attendance"),
        notices_title: tr.t("section-child-notices"),
        notices_empty: tr.t("empty-child-notices"),
        show_statement: statement,
        statement_title: tr.t("section-child-statement"),
        statement_empty: tr.t("empty-child-statement"),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

#[derive(Template)]
#[template(path = "family/student_profile.html")]
#[allow(dead_code)]
struct StudentProfilePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    school_number: String,
    status_label: String,
    relationship: String,
    profile_title: String,
    details: Vec<Detail>,
    history_only: bool,
    history_note: String,
}

/// `GET /s/{slug}/student/profile`: the student's own record. 403 for any other role, and for a
/// student whose person has no record; nothing about a guardian is read.
async fn student_profile(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let Some(Own { record, birth_sex, .. }) = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let actor = req.actor.clone();
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let page = StudentProfilePage {
        layout: layout_for_actor(&actor, tr, &name),
        tr,
        shell: Shell::new(&actor, tr, &memberships).at(&auth.path),
        title: name,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("action-back"),
        school_number: arabic::digits::localise_digits(&record.school_number, tr.digits),
        status_label: status_chip(tr, record.status, record.sex),
        relationship: String::new(),
        profile_title: tr.t("student-record-title"),
        details: details(tr, &SchoolFormat::new(&actor.school, tr), &record, birth_sex),
        history_only: !is_current(record.status),
        history_note: tr.t("family-child-history-only"),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
