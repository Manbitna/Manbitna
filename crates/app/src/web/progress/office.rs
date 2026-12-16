//! The group roster, the one-pupil printout and the school's deduction (feature 029, slice 3; FR-004,
//! FR-011). The roster computes every pupil from one query per source.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::progress::{self, Entry};
use domain::progress::MAX_DEDUCTION;
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use super::periods::{Nav, Periods, Results};
use super::{dated, href, passage_text, student_of, subject};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name, home_path};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, Column, HeaderAction, Tab, TableRow};
use crate::web::attendance_ui::allow_action;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub(super) fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/groups/{id}/progress", get(roster))
        .route(
            "/s/{slug}/{role}/students/{student_id}/progress/print",
            get(staff_print),
        )
        .route(
            "/s/{slug}/{role}/family/progress/{student_id}/print",
            get(family_print),
        )
        .route(
            "/s/{slug}/{role}/office/progress-settings",
            get(settings).post(save_settings),
        )
}

/// The roster filters.
const FILTERS: [&str; 4] = ["all", "incomplete", "homework", "absent"];
/// Unexcused and excused days from which a pupil counts as repeatedly absent.
const REPEATED_ABSENCE: u32 = 2;

#[derive(Template)]
#[template(path = "progress/roster.html")]
#[allow(dead_code)]
struct RosterPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    exercises_href: String,
    period: Nav,
    filters: Vec<Tab>,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
}

async fn roster(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let group = params
        .get("id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    let today = actor.school.today;
    if !allow_action(
        &req,
        Action::ViewProgress,
        &Resource::Group {
            school_id: actor.school_id,
            group_id: group,
        },
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (row, pupils) = progress::group_roster(&req.tx, group, today)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let title = row.label.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let periods = Periods::load(&req, tr, &fmt, &query)
        .await
        .map_err(|e| auth.internal(e))?;
    let range = periods.range();
    let ids: Vec<Uuid> = pupils.iter().map(|p| p.student_id).collect();
    let records = progress::results_of(&req.tx, &ids, range.from, range.to)
        .await
        .map_err(|e| auth.internal(e))?;
    let mut lessons: HashMap<Uuid, Vec<&Entry>> = HashMap::new();
    for (student, entry) in &records.lessons {
        lessons.entry(*student).or_default().push(entry);
    }
    let mut days: HashMap<Uuid, Vec<_>> = HashMap::new();
    for (student, day, excused) in &records.days {
        days.entry(*student).or_default().push((*day, *excused));
    }

    let owing: std::collections::HashSet<Uuid> = records
        .homework
        .iter()
        .filter(|h| domain::progress::outstanding(h.due_on, today, h.received))
        .map(|h| h.student)
        .collect();

    let asked = query
        .get("filter")
        .and_then(|f| FILTERS.into_iter().find(|k| k == f))
        .unwrap_or(FILTERS[0]);
    let path = school_path(
        &actor.school.slug,
        format_args!("/{}/groups/{group}/progress", actor.role.as_str()),
    );
    let kept = periods.query();
    let rows = pupils
        .iter()
        .filter_map(|p| {
            let results = Results::of(
                lessons.get(&p.student_id).into_iter().flatten().copied(),
                days.get(&p.student_id).into_iter().flatten().copied(),
                records.deduction,
                range,
            );
            let shown = match asked {
                "incomplete" => results.totals.credited < results.totals.assigned,
                "homework" => owing.contains(&p.student_id),
                "absent" => results.unexcused + results.excused >= REPEATED_ABSENCE,
                _ => true,
            };
            let report = href(&actor.school.slug, actor.role, p.student_id);
            let report = if kept.is_empty() {
                report
            } else {
                format!("{report}?{kept}")
            };
            shown.then(|| TableRow {
                cells: vec![
                    Cell::link(p.name.clone(), report),
                    Cell::plain(results.absence(tr, &fmt)),
                    Cell::plain(results.mark(tr, &fmt)),
                    Cell::plain(results.repetition(tr, &fmt)),
                ],
                ..TableRow::default()
            })
        })
        .collect();
    let mut nav = Nav::new(&periods, tr, &path);
    // The switcher keeps the filter, and the filters keep the period.
    for link in nav
        .tabs
        .iter_mut()
        .map(|t| &mut t.href)
        .chain([&mut nav.earlier, &mut nav.later])
    {
        if !link.is_empty() {
            link.push_str(&format!("&filter={asked}"));
        }
    }
    let page = RosterPage {
        layout,
        tr,
        shell,
        title,
        actions: Vec::new(),
        exercises_href: school_path(
            &actor.school.slug,
            format_args!("/{}/groups/{group}/exercises", actor.role.as_str()),
        ),
        back_href: match actor.role {
            Role::Teacher => school_path(
                &actor.school.slug,
                format_args!("/{}/groups/{group}", actor.role.as_str()),
            ),
            _ => school_path(
                &actor.school.slug,
                format_args!("/{}/office/groups/{group}", actor.role.as_str()),
            ),
        },
        period: nav,
        filters: FILTERS
            .map(|f| Tab {
                label: tr.t(&format!("progress-filter-{f}")),
                href: if kept.is_empty() {
                    format!("{path}?filter={f}")
                } else {
                    format!("{path}?filter={f}&{kept}")
                },
                selected: f == asked,
                badge: String::new(),
            })
            .to_vec(),
        columns: [
            "progress-pupil",
            "progress-absence",
            "progress-memorization",
            "progress-repetition",
        ]
        .map(|k| Column {
            label: tr.t(k),
            ..Column::default()
        })
        .to_vec(),
        rows,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// One line of a result on paper.
struct Line {
    label: String,
    current: String,
    previous: String,
}

/// What fits on one A4 page beside the results and the note.
const PRINTED_ABSENCES: usize = 12;
const PRINTED_LESSONS: usize = 10;

#[derive(Template)]
#[template(path = "progress/print.html")]
#[allow(dead_code)]
struct PrintPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    school: String,
    back_href: String,
    period: String,
    previous_label: String,
    lines: Vec<Line>,
    absences: Vec<(String, String)>,
    lessons: Vec<String>,
    /// How many more there are than the page holds.
    more_absences: String,
    more_lessons: String,
    attendance: bool,
    note: Option<progress::Note>,
}

async fn print(
    auth: Auth,
    db: Db,
    params: HashMap<String, String>,
    query: HashMap<String, String>,
    family: bool,
) -> Result<Response, Problem> {
    let student = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if family != (req.actor.role == Role::Guardian) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let subject = subject(&req, &auth, student).await?;
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(&req, &auth, &subject.name).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let digits = |n: usize| fmt.digits(&n.to_string());
    let periods = Periods::load(&req, tr, &fmt, &query)
        .await
        .map_err(|e| auth.internal(e))?;
    let (range, both) = (periods.range(), periods.both());
    let records = progress::results_of(&req.tx, &[student], both.from, both.to)
        .await
        .map_err(|e| auth.internal(e))?;
    let entries: Vec<Entry> = records.lessons.into_iter().map(|(_, e)| e).collect();
    let results = |range| {
        Results::of(
            entries.iter(),
            records.days.iter().map(|d| (d.1, d.2)),
            records.deduction,
            range,
        )
    };
    let current = results(range).stats(tr, &fmt, subject.attendance);
    let previous = periods
        .previous
        .as_ref()
        .map(|p| results(p.range).stats(tr, &fmt, subject.attendance));
    let lines = current
        .into_iter()
        .enumerate()
        .map(|(i, s)| Line {
            label: s.label,
            current: s.value,
            previous: previous
                .as_ref()
                .and_then(|p| p.get(i))
                .map(|s| s.value.clone())
                .unwrap_or_default(),
        })
        .collect();

    let days: Vec<_> = records
        .days
        .iter()
        .filter(|d| subject.attendance && range.contains(d.1))
        .map(|d| (d.1, d.2))
        .collect();
    let within: Vec<&Entry> = entries
        .iter()
        .filter(|e| range.contains(e.lesson.taught_on))
        .collect();
    let more = |total: usize, shown: usize| match total.saturating_sub(shown) {
        0 => String::new(),
        n => tr.t_args(
            "progress-print-more",
            &Args::new().num("count", n as i64).str("shown", digits(n)),
        ),
    };
    let (more_absences, more_lessons) = (
        more(days.len(), PRINTED_ABSENCES),
        more(within.len(), PRINTED_LESSONS),
    );
    let mut absences = dated(tr, &fmt, days);
    absences.truncate(PRINTED_ABSENCES);
    let lessons = within
        .iter()
        .take(PRINTED_LESSONS)
        .map(|e| {
            let l = &e.lesson;
            let mut parts = vec![fmt.date(l.taught_on), passage_text(tr, &fmt, l.passage)];
            if let Some(mark) = l.mark {
                parts.push(
                    tr.t_args(
                        "progress-mark-value",
                        &Args::new()
                            .str("mark", digits(mark as usize))
                            .str("max", digits(domain::progress::MAX_MARK as usize)),
                    ),
                );
            }
            if l.target > 0 {
                parts.push(
                    tr.t_args(
                        "progress-repeat-value",
                        &Args::new()
                            .str("done", digits(e.done as usize))
                            .str("target", digits(l.target as usize)),
                    ),
                );
            }
            parts.join(" · ")
        })
        .collect();
    let note = progress::note(&req.tx, student, &periods.terms_within())
        .await
        .map_err(|e| auth.internal(e))?;

    let report = href(&actor.school.slug, actor.role, student);
    let kept = periods.query();
    let page = PrintPage {
        layout,
        tr,
        shell,
        title: subject.name,
        school: display_name(
            Some(&actor.school.name_ar),
            actor.school.name_latin.as_deref(),
        ),
        back_href: if kept.is_empty() {
            report
        } else {
            format!("{report}?{kept}")
        },
        period: periods
            .current
            .as_ref()
            .map(|p| p.label.clone())
            .unwrap_or_else(|| tr.t("progress-no-period")),
        previous_label: periods
            .previous
            .as_ref()
            .map(|p| p.label.clone())
            .unwrap_or_default(),
        lines,
        absences,
        lessons,
        more_absences,
        more_lessons,
        attendance: subject.attendance,
        note,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn staff_print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    print(auth, db, params, query, false).await
}

async fn family_print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    print(auth, db, params, query, true).await
}

#[derive(Template)]
#[template(path = "progress/settings.html")]
#[allow(dead_code)]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    action: String,
    deduction: String,
    help: String,
    error: String,
}

async fn may_configure(req: &Request<'_>, auth: &Auth) -> Result<(), Problem> {
    let resource = Resource::School(req.actor.school_id);
    if allow_action(
        req,
        Action::ManageProgressSettings,
        &resource,
        req.actor.school.today,
    )
    .await
    {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn settings_page(
    req: &Request<'_>,
    auth: &Auth,
    saved: bool,
    typed: Option<String>,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr_title = crate::page::translator_for_actor(actor).t("progress-settings");
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let max = || Args::new().str("max", fmt.digits(&MAX_DEDUCTION.to_string()));
    let (status, error) = match typed {
        Some(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            tr.t_args("progress-error-deduction", &max()),
        ),
        None => (StatusCode::OK, String::new()),
    };
    let deduction = match typed {
        Some(typed) => typed,
        None => progress::deduction(&req.tx)
            .await
            .map_err(|e| auth.internal(e))?
            .to_string(),
    };
    let page = SettingsPage {
        layout,
        tr,
        shell,
        title: tr_title,
        actions: Vec::new(),
        back_href: home_path(&actor.school.slug, actor.role),
        notice: saved.then(|| tr.t("progress-notice-settings")),
        action: school_path(
            &actor.school.slug,
            format_args!("/{}/office/progress-settings", actor.role.as_str()),
        ),
        deduction,
        help: tr.t_args("progress-deduction-help", &max()),
        error,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn settings(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_configure(&req, &auth).await?;
    settings_page(&req, &auth, query.contains_key("saved"), None).await
}

async fn save_settings(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    may_configure(&req, &auth).await?;
    let typed = Form::parse(&body).text("deduction");
    let points = arabic::digits::fold_digits(&typed)
        .parse::<u32>()
        .ok()
        .filter(|p| *p <= MAX_DEDUCTION);
    let Some(points) = points else {
        return settings_page(&req, &auth, false, Some(typed)).await;
    };
    progress::set_deduction(&req, uuid_v7((config.now_ms)()), points)
        .await
        .map_err(|e| auth.internal(e))?;
    let to = school_path(
        &req.actor.school.slug,
        format_args!(
            "/{}/office/progress-settings?saved=1",
            req.actor.role.as_str()
        ),
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
