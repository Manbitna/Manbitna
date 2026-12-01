//! Role homes (feature 001 T045, T046; FR-012, FR-013; web-routes.md "Role homes").
//!
//! `GET /s/{slug}/{role}/` shows the sections of the person's active role, each with its Arabic
//! empty state until features 002 to 007 fill it. The request starts with `app.begin_request`: a
//! person who does not hold that role in that school gets the 403 page and nothing of the home is
//! read (quickstart V3). The student and guardian homes are US3 and are built by `web::family`.

use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Role;
use i18n::{Args, Translator};

use crate::Config;
use crate::auth::Auth;
use crate::homes::{SectionDef, areas, sections};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::schedule::{self, Home, Row};
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{now_utc, school_today};
use crate::web::students::directory::{Row as QueueRow, row_of};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/", get(home))
        .route("/s/{slug}/{role}", get(with_slash))
}

async fn with_slash(axum::extract::Path((slug, role)): axum::extract::Path<(String, String)>) -> Response {
    see_other(&format!("/s/{slug}/{role}/"))
}

/// One section, ready to show.
pub struct Section {
    pub id: &'static str,
    pub title: String,
    pub empty: String,
    pub icon: &'static str,
    /// Filled by feature 003 (T115) for `next_session`, `todays_groups`, `timetable` and `todays_classes`:
    /// a banner, summary lines, the featured session (the teacher's next) and the rows.
    pub has_content: bool,
    pub banner: Option<String>,
    pub lines: Vec<String>,
    pub featured: Option<Row>,
    pub rows: Vec<Row>,
    pub link_label: String,
    pub link_href: String,
}

fn icon_of(id: &str) -> &'static str {
    match id {
        "todays_groups" | "children" => "users",
        "uncovered_sessions" => "triangle-alert",
        "missing_registers" | "registers_due" => "clipboard-check",
        "notices" => "bell",
        "balances" | "open_pay_records" => "wallet",
        "enrolment_queue" => "user-plus",
        "timetable" => "calendar",
        "cover_desk" => "refresh-cw",
        "office_inbox" => "inbox",
        "next_session" => "clock",
        "due_instalments" => "banknote",
        "receipts" => "receipt",
        _ => "book-open",
    }
}

/// The sections of a home with their words.
pub fn section_views(defs: &[SectionDef], tr: Translator) -> Vec<Section> {
    defs.iter()
        .map(|d| Section {
            id: d.id,
            title: tr.t(d.title_key),
            empty: tr.t(d.empty_key),
            icon: icon_of(d.id),
            has_content: false,
            banner: None,
            lines: Vec::new(),
            featured: None,
            rows: Vec::new(),
            link_label: String::new(),
            link_href: String::new(),
        })
        .collect()
}

/// A sensitive area the person's grants open (feature 001 T077): a link, and its empty state.
pub struct AreaView {
    pub id: &'static str,
    pub title: String,
    pub empty: String,
    pub href: String,
    pub open_label: String,
}

fn area_views(actor: &db::context::Actor, tr: Translator) -> Vec<AreaView> {
    areas(actor.role, &actor.permissions)
        .into_iter()
        .map(|a| AreaView {
            id: a.id,
            title: tr.t(a.title_key),
            empty: tr.t(a.empty_key),
            href: format!("/s/{}/{}/{}", actor.school.slug, actor.role.as_str(), a.path),
            open_label: tr.t("action-open"),
        })
        .collect()
}

macro_rules! home_page {
    ($name:ident, $path:literal) => {
        #[derive(Template)]
        #[template(path = $path)]
        #[allow(dead_code)]
        struct $name {
            layout: Layout,
            tr: Translator,
            shell: Shell,
            title: String,
            actions: Vec<HeaderAction>,
            sections: Vec<Section>,
            areas: Vec<AreaView>,
            no_access: String,
            /// The enrolment queue of an office home (feature 002 T061): empty for any other role.
            queue: Vec<QueueRow>,
            /// Where the queue's heading goes (the directory); empty when there is none.
            queue_href: String,
        }
    };
}
home_page!(DirectorHome, "homes/director.html");
home_page!(AdministratorHome, "homes/administrator.html");
home_page!(TeacherHome, "homes/teacher.html");
home_page!(FinanceHome, "homes/finance_officer.html");

async fn home(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    // The family homes ask the relationship policy for their data (feature 001 T060).
    match request.actor.role {
        Role::Guardian => return crate::web::family::guardian_home(&auth, request).await,
        Role::Student => return crate::web::family::student_home(&auth, request).await,
        _ => {}
    }
    let actor = request.actor.clone();
    let now = now_utc(&config);
    let today = school_today(&actor, now);
    let memberships = db::context::my_memberships(&request.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    // The enrolment queue (feature 002 T061): applicants and students needing attention, at most 20.
    let queued = crate::students::enrolment_queue(&request).await.map_err(|e| auth.internal(e))?;
    // What the schedule adds to the home (feature 003 T115): the next session, today's groups, the timetable.
    let schedule_home = schedule::home_data(&request).await.map_err(|e| auth.internal(e))?;
    // Feature 004 T055: attendance today counts for director, administrator and cover coordinator.
    let is_coordinator = if actor.role == Role::Teacher {
        db::relationships::cover::is_cover_coordinator(&request.tx, actor.membership_id, today).await
    } else {
        false
    };
    let attendance_today = if actor.role.is_office() || is_coordinator {
        Some(db::absences::today_summary(&request.tx, today, now).await.map_err(|e| auth.internal(e))?)
    } else {
        None
    };
    let teacher_registers = if actor.role == Role::Teacher {
        db::registers::list_mine(&request.tx, actor.person_id, today, today + chrono::Duration::days(3), now)
            .await
            .map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    request.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let queue: Vec<QueueRow> = queued.iter().map(|h| row_of(h, tr, &actor, true)).collect();
    let queue_href = if queued.is_empty() { String::new() } else { format!("/s/{}/{}/students", actor.school.slug, actor.role.as_str()) };
    let headers = axum::http::HeaderMap::new();
    let shell = Shell::new(&actor, tr, &memberships).at(&auth.path);
    let layout = layout_for_actor(&actor, tr, tr.t("home-title"));
    let mut section_defs = sections(actor.role, &actor.permissions);
    if is_coordinator {
        section_defs.insert(
            0,
            SectionDef {
                id: "cover_desk",
                title_key: "section-cover-desk",
                empty_key: "empty-cover-desk",
            },
        );
    }
    let mut sections = section_views(&section_defs, tr);
    fill_schedule(&mut sections, &schedule_home, &actor, tr);
    if let Some(ref att) = attendance_today {
        fill_attendance_office(&mut sections, att, &actor, tr);
    }
    if actor.role == Role::Teacher {
        fill_teacher_registers(&mut sections, &teacher_registers, &actor, tr);
    }
    let title = tr.t("home-title");
    let areas = area_views(&actor, tr);
    let no_access = tr.t("home-no-access");
    let mut actions = Vec::new();
    if crate::page::may(&actor, domain::Action::ListStudents) {
        actions.push(HeaderAction {
            icon: "users".into(),
            label: tr.t("students-directory-title"),
            href: format!("/s/{}/{}/students", actor.school.slug, actor.role.as_str()),
        });
    }
    if !shell.admin_href.is_empty() {
        actions.push(HeaderAction {
            icon: "settings".into(),
            label: shell.admin_label.clone(),
            href: shell.admin_href.clone(),
        });
    }
    if !shell.settings_href.is_empty() {
        actions.push(HeaderAction {
            icon: "school".into(),
            label: tr.t("settings-title"),
            href: shell.settings_href.clone(),
        });
    }
    let response = match actor.role {
        Role::Director => render(
            StatusCode::OK,
            &DirectorHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::Administrator => render(
            StatusCode::OK,
            &AdministratorHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::Teacher => render(
            StatusCode::OK,
            &TeacherHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        Role::FinanceOfficer => render(
            StatusCode::OK,
            &FinanceHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href },
            &headers,
        ),
        // Answered above by `web::family`.
        Role::Student | Role::Guardian => Err(auth.problem(ProblemCode::Internal)),
    }?;
    Ok(no_store(response))
}

/// Fills the schedule sections of a home (feature 003 T115): `next_session` (teacher), `todays_groups` (director),
/// `timetable` (administrator) and `todays_classes` (student). The other sections are left as they are.
pub fn fill_schedule(sections: &mut [Section], home: &Home, actor: &db::context::Actor, tr: Translator) {
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let root = format!("/s/{}/{}", actor.school.slug, actor.role.as_str());
    let office = format!("{root}/office");
    for section in sections.iter_mut() {
        match (section.id, home) {
            ("next_session", Home::Teacher(views)) if !views.is_empty() => {
                let rows: Vec<Row> = views.iter().map(|v| schedule::row(v, tr, &fmt, "")).collect();
                let next = views.iter().position(|v| v.status != "cancelled");
                section.has_content = true;
                if let Some(i) = next {
                    let when = fmt.date(views[i].date);
                    section.lines.push(tr.t_args("schedule-next-on", &Args::new().str("date", when)));
                    section.featured = Some(rows[i].clone());
                    section.rows = rows.into_iter().enumerate().filter(|(j, _)| *j != i && views[*j].date == views[i].date).map(|(_, r)| r).collect();
                } else {
                    section.rows = rows;
                }
                section.link_label = tr.t("schedule-week-link");
                section.link_href = format!("{root}/schedule");
            }
            ("next_session", Home::Teacher(_)) => {
                section.link_label = tr.t("schedule-week-link");
                section.link_href = format!("{root}/schedule");
            }
            ("todays_classes", Home::Student { sessions, holiday }) => {
                section.banner = holiday.as_ref().map(|(k, l)| schedule::holiday_banner(tr, k, l));
                section.rows = sessions.iter().map(|v| schedule::row(v, tr, &fmt, "")).collect();
                section.has_content = section.banner.is_some() || !section.rows.is_empty();
                section.link_label = tr.t("schedule-week-link");
                section.link_href = format!("{root}/schedule");
            }
            ("todays_groups", Home::Office { today, .. }) => {
                section.banner = today.closure.as_ref().map(|(k, l)| schedule::holiday_banner(tr, k, l));
                let count = |n: usize| fmt.digits(&n.to_string());
                if !today.groups.is_empty() {
                    section.lines.push(tr.t_args("today-groups-count", &Args::new().str("count", count(today.groups.len()))));
                }
                if !today.needs_teacher.is_empty() {
                    section.lines.push(tr.t_args("today-needs-count", &Args::new().str("count", count(today.needs_teacher.len()))));
                }
                section.rows = today.groups.iter().flat_map(|(_, _, views)| views.iter()).map(|v| schedule::row(v, tr, &fmt, &format!("{office}/sessions/{}/change", v.id))).collect();
                section.has_content = section.banner.is_some() || !section.rows.is_empty();
                section.link_label = tr.t("today-title");
                section.link_href = format!("{office}/today");
            }
            ("timetable", Home::Office { today, drafts, .. }) => {
                let count = |n: i64| fmt.digits(&n.to_string());
                section.has_content = true;
                section.banner = today.closure.as_ref().map(|(k, l)| schedule::holiday_banner(tr, k, l));
                section.lines.push(tr.t_args("today-counts", &Args::new().str("scheduled", count(today.scheduled)).str("changed", count(today.changed)).str("cancelled", count(today.cancelled))));
                if !today.needs_teacher.is_empty() {
                    section.lines.push(tr.t_args("today-needs-count", &Args::new().str("count", count(today.needs_teacher.len() as i64))));
                }
                if *drafts > 0 {
                    section.lines.push(tr.t_args("changes-drafts-waiting", &Args::new().str("count", count(*drafts))));
                }
                section.link_label = tr.t("timetable-title");
                section.link_href = format!("{office}/timetables");
            }
            _ => {}
        }
    }
}

/// Fills feature 004's `uncovered_sessions`, `cover_desk`, `missing_registers` and `registers_due`
/// sections on the director, administrator and cover-coordinator homes (T055, T076, T118).
fn fill_attendance_office(
    sections: &mut [Section],
    att: &db::absences::TodaySummary,
    actor: &db::context::Actor,
    tr: Translator,
) {
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let root = format!("/s/{}/{}", actor.school.slug, actor.role.as_str());
    let cover_href = format!("{root}/cover");
    let outstanding_href = format!("{root}/registers/outstanding");
    let num = |n: i64| fmt.digits(&n.to_string());
    for section in sections.iter_mut() {
        match section.id {
            "uncovered_sessions" | "cover_desk" => {
                section.link_label = tr.t("home-open-cover-desk");
                section.link_href = cover_href.clone();
                if att.pending > 0 || att.pending_confirmation > 0 || !att.today_absences.is_empty() {
                    section.has_content = true;
                    section.lines.push(tr.t_args("home-uncovered-count", &Args::new().str("count", num(att.pending))));
                    if att.pending_confirmation > 0 {
                        section.lines.push(tr.t_args(
                            "home-pending-confirmation-count",
                            &Args::new().str("count", num(att.pending_confirmation)),
                        ));
                    }
                    for a in &att.today_absences {
                        section.lines.push(format!(
                            "{} — {}",
                            a.staff_name,
                            tr.t(&format!("absence-status-{}", a.status.as_str()))
                        ));
                    }
                }
            }
            "missing_registers" | "registers_due" if actor.role.is_office() => {
                section.link_label = tr.t("action-open");
                section.link_href = outstanding_href.clone();
                if att.registers_outstanding > 0 {
                    section.has_content = true;
                    section.lines.push(format!(
                        "{}: {}",
                        tr.t("section-missing-registers"),
                        num(att.registers_outstanding)
                    ));
                }
            }
            _ => {}
        }
    }
}

/// Fills the teacher home `registers_due` section with cover badges for substitutes (T076, T101).
fn fill_teacher_registers(
    sections: &mut [Section],
    items: &[db::registers::MyRegisterItem],
    actor: &db::context::Actor,
    tr: Translator,
) {
    let root = format!("/s/{}/teacher", actor.school.slug);
    for section in sections.iter_mut() {
        if section.id == "registers_due" {
            section.link_label = tr.t("register-my-title");
            section.link_href = format!("{root}/registers");
            if !items.is_empty() {
                section.has_content = true;
                for item in items.iter().take(5) {
                    let badge = if item.cover { format!(" · {}", tr.t("cover-badge")) } else { String::new() };
                    section.lines.push(format!(
                        "{} ({}-{}) — {}{}",
                        item.session.group_label,
                        item.session.start_time.format("%H:%M"),
                        item.session.end_time.format("%H:%M"),
                        tr.t(item.status.message_key()),
                        badge
                    ));
                }
            }
        }
    }
}
