//! Goals, recognition and certificates (feature 029, slice 5; FR-029, FR-030). Awards are computed on
//! every request, so a correction changes them without a second record.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::progress::{self, Entry};
use domain::progress::{
    self as rules, Award, Goals, Lesson, MAX_NEW_TARGET, MAX_REVISION_TARGET, PeriodKind,
};
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use super::periods::Periods;
use super::{Subject, href, may, student_of, subject};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::render::SchoolFormat;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/students/{student_id}/progress/goals",
            post(save),
        )
        .route(
            "/s/{slug}/{role}/students/{student_id}/progress/certificates/{award}",
            get(staff_certificate),
        )
        .route(
            "/s/{slug}/{role}/family/progress/{student_id}/certificates/{award}",
            get(family_certificate),
        )
}

/// The goals of the shown period, how far they are, and what it earned.
pub(super) struct Earned {
    goals: Goals,
    done: (u32, u32),
    awards: Vec<Award>,
}

pub(super) async fn load(
    req: &Request<'_>,
    subject: &Subject,
    periods: &Periods,
    entries: &[Entry],
    days: &[(Uuid, NaiveDate, bool)],
) -> db::Result<Earned> {
    let Some(current) = periods.current.as_ref() else {
        return Ok(Earned {
            goals: Goals::default(),
            done: (0, 0),
            awards: Vec::new(),
        });
    };
    let range = current.range;
    let goals = progress::goals(&req.tx, subject.id, periods.kind).await?;
    // A guardian without attendance on their link learns nothing about it, not even the star.
    let recorded_days = match subject.attendance {
        true => progress::recorded_days(&req.tx, subject.id, range.from, range.to).await?,
        false => 0,
    };
    let lessons: Vec<&Lesson> = entries.iter().map(|e| &e.lesson).collect();
    let missed = days.iter().filter(|d| range.contains(d.1)).count();
    let awards = rules::awards(&rules::Record {
        lessons: &lessons,
        range,
        previous: periods.previous.as_ref().map(|p| p.range),
        recorded_days,
        missed_days: u32::try_from(missed).unwrap_or(u32::MAX),
        goals,
    });
    Ok(Earned {
        goals,
        done: rules::passages(lessons.iter().copied(), range),
        awards,
    })
}

/// What the report page shows of them.
pub(super) struct Section {
    pub lines: Vec<String>,
    /// `(name, certificate address)`.
    pub awards: Vec<(String, String)>,
    pub can_set: bool,
    pub action: String,
    pub period: &'static str,
    pub new: String,
    pub revision: String,
}

pub(super) fn section(
    tr: Translator,
    fmt: &SchoolFormat,
    earned: &Earned,
    periods: &Periods,
    page_href: &str,
    can_set: bool,
) -> Section {
    let digits = |n: u32| fmt.digits(&n.to_string());
    let line = |key: &str, done: u32, target: u32| {
        (target > 0).then(|| {
            tr.t_args(
                "progress-goal-line",
                &Args::new()
                    .str("label", tr.t(key))
                    .str("done", digits(done))
                    .str("target", digits(target)),
            )
        })
    };
    let kept = periods.query();
    let query = if kept.is_empty() {
        String::new()
    } else {
        format!("?{kept}")
    };
    Section {
        lines: [
            line("progress-goal-new", earned.done.0, earned.goals.new),
            line(
                "progress-goal-revision",
                earned.done.1,
                earned.goals.revision,
            ),
        ]
        .into_iter()
        .flatten()
        .collect(),
        awards: earned
            .awards
            .iter()
            .map(|a| {
                (
                    tr.t(&format!("progress-award-{}", a.as_str())),
                    format!("{page_href}/certificates/{}{query}", a.as_str()),
                )
            })
            .collect(),
        can_set,
        action: format!("{page_href}/goals"),
        period: periods.kind.as_str(),
        new: earned.goals.new.to_string(),
        revision: earned.goals.revision.to_string(),
    }
}

async fn save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req, Action::SetProgressGoals, student).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let target = |name: &str, max: u32| match form.text(name) {
        typed if typed.is_empty() => Some(0),
        typed => arabic::digits::fold_digits(&typed)
            .parse::<u32>()
            .ok()
            .filter(|n| *n <= max),
    };
    let (Some(kind), Some(new), Some(revision)) = (
        PeriodKind::parse(&form.text("period")),
        target("new", MAX_NEW_TARGET),
        target("revision", MAX_REVISION_TARGET),
    ) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    progress::set_goals(
        &req,
        uuid_v7((config.now_ms)()),
        student,
        kind,
        Goals { new, revision },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let to = format!(
        "{}?period={}&notice=goals",
        href(&req.actor.school.slug, req.actor.role, student),
        kind.as_str()
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

#[derive(Template)]
#[template(path = "progress/certificate.html")]
#[allow(dead_code)]
struct CertificatePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    school: String,
    award: String,
    period: String,
    back_href: String,
}

async fn certificate(
    auth: Auth,
    db: Db,
    params: HashMap<String, String>,
    query: HashMap<String, String>,
    family: bool,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let not_found = || auth.problem(ProblemCode::NotFound);
    let award = params
        .get("award")
        .and_then(|a| Award::parse(a))
        .ok_or_else(not_found)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if family != (req.actor.role == Role::Guardian) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(&req, &auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let periods = Periods::load(&req, tr, &fmt, &query)
        .await
        .map_err(|e| auth.internal(e))?;
    let both = periods.both();
    let records = progress::results_of(&req.tx, &[student], both.from, both.to)
        .await
        .map_err(|e| auth.internal(e))?;
    let entries: Vec<Entry> = records.lessons.into_iter().map(|(_, e)| e).collect();
    let earned = load(&req, &subject, &periods, &entries, &records.days)
        .await
        .map_err(|e| auth.internal(e))?;
    // Only an earned one exists (contracts/web-routes.md).
    if !earned.awards.contains(&award) {
        return Err(not_found());
    }
    let report = href(&actor.school.slug, actor.role, student);
    let kept = periods.query();
    let page = CertificatePage {
        layout,
        tr,
        shell,
        title: subject.name,
        school: display_name(
            Some(&actor.school.name_ar),
            actor.school.name_latin.as_deref(),
        ),
        award: tr.t(&format!("progress-award-{}", award.as_str())),
        period: periods
            .current
            .as_ref()
            .map(|p| p.label.clone())
            .unwrap_or_default(),
        back_href: if kept.is_empty() {
            report
        } else {
            format!("{report}?{kept}")
        },
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn staff_certificate(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    certificate(auth, db, params, query, false).await
}

async fn family_certificate(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    certificate(auth, db, params, query, true).await
}
