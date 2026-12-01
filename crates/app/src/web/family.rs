//! Guardian and student homes, web (feature 001 T060; FR-015, FR-016; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/guardian/` is the child chooser: the children the guardian is linked to today,
//! nobody else's. `GET /s/{slug}/guardian/child/{studentId}` is one child's page; the access policy
//! asks the family `RelationshipProvider` before anything of the child is read, and a child who is
//! not linked answers 403 (quickstart V3). `GET /s/{slug}/student/` shows the student's own record
//! and the sections of the student's home, and nothing about anyone else.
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
use crate::page::{Shell, display_name, home_path, layout_for_actor, translator_for_actor};
use crate::students::status_word;
use crate::ui::{Detail, HeaderAction};
use crate::web::home::{Section, section_views};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/child/{student_id}", get(child))
}

/// A date for people: digits in the school's style.
fn day(date: chrono::NaiveDate, tr: Translator) -> String {
    arabic::digits::localise_digits(&date.to_string(), tr.digits)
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
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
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
                    .map(|s| status_word(tr, s, c.sex))
                    .unwrap_or_default(),
            }
        })
        .collect();
    let page = GuardianHome {
        layout: layout_for_actor(&actor, tr, tr.t("home-title")),
        tr,
        shell: Shell::new(&actor, tr, &memberships),
        title: tr.t("home-title"),
        actions: Vec::new(),
        children_title: tr.t("section-child-chooser"),
        empty: tr.t("empty-child-chooser"),
        children,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The details list of a student record, for the family pages.
fn details(tr: Translator, record: &db::students::Record, birth_sex: bool) -> Vec<Detail> {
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
            value: day(record.date_of_birth, tr),
            ltr: false,
        });
    }
    rows.push(Detail {
        label: tr.t("students-detail-status"),
        value: format!(
            "{} · {}",
            status_word(tr, record.status, record.sex),
            tr.t_args("students-status-since", &Args::new().str("date", day(record.status_since, tr)))
        ),
        ltr: false,
    });
    rows
}

/// The student's home: their own record and the sections of the role. The request is committed here.
pub async fn student_home(auth: &Auth, req: Request<'_>) -> Result<Response, Problem> {
    let actor = req.actor.clone();
    let own = crate::family::load_own(&req).await.map_err(|e| auth.internal(e))?;
    let memberships =
        db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let details = match &own {
        Some(Own { record, birth_sex, .. }) => details(tr, record, *birth_sex),
        None => Vec::new(),
    };
    let page = StudentHome {
        layout: layout_for_actor(&actor, tr, tr.t("home-title")),
        tr,
        shell: Shell::new(&actor, tr, &memberships),
        title: tr.t("home-title"),
        actions: Vec::new(),
        record_title: tr.t("student-record-title"),
        details,
        sections: section_views(&sections(actor.role, &actor.permissions), tr),
        areas: Vec::new(),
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
    let page = ChildPage {
        layout: layout_for_actor(&actor, tr, &name),
        tr,
        shell: Shell::new(&actor, tr, &memberships),
        title: name,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("action-back"),
        school_number: arabic::digits::localise_digits(&record.school_number, tr.digits),
        status_label: status_word(tr, record.status, record.sex),
        relationship: relationship_word,
        profile_title: tr.t("family-profile-title"),
        details: details(tr, &record, birth_sex),
        show_attendance: attendance,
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
