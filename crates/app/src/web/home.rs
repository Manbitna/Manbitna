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
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Timelike, Utc};
use domain::attendance::RegisterState;
use domain::{Action, Role};
use i18n::{Args, Translator};

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::homes::{SectionDef, areas, sections};
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, may, translator_for_actor};
use crate::render::SchoolFormat;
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
    see_other(&school_path(&slug, format_args!("/{role}/")))
}

/// A direct register link with the same workflow status as the register page.
pub struct RegisterLink {
    pub href: String,
    pub primary: String,
    pub secondary: String,
    pub chip_kind: &'static str,
    pub chip_label: String,
}

pub struct NoticeLink {
    pub href: String,
    pub primary: String,
    pub secondary: String,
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
    pub register_links: Vec<RegisterLink>,
    pub notice_links: Vec<NoticeLink>,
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
            register_links: Vec::new(),
            notice_links: Vec::new(),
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
            href: school_path(&actor.school.slug, format_args!("/{}/{}", actor.role.as_str(), a.path)),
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
            /// The band (012 FR-022): the date and the greeting.
            date: String,
            greeting: String,
            band_actions: Vec<crate::homes::BandAction>,
            /// 047: the person's own supervisions.
            duties: Vec<crate::web::activities::supervisor::Card>,
            voice_groups: Vec<crate::web::voice_lessons::HomeCard>,
        }
    };
}
home_page!(TeacherHome, "homes/teacher.html");

/// The director's, administrator's and finance officer's home (012 US1, FR-021, FR-025).
#[derive(Template)]
#[template(path = "homes/director.html")]
struct OfficeHomePage {
    notification_badge: i64,
    notification_badge_label: String,
    notification_href: Option<String>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    v: crate::homes::OfficeHomeView,
    tuition: Option<crate::web::finance::follow_up::HomeBlock>,
    duties: Vec<crate::web::activities::supervisor::Card>,
    /// 053 FR-004: `(line, end address)` of each open operator access, for those who may end it.
    support_open: Vec<(String, String)>,
}

/// The office home: one statement for every block (`db::homes::office`), only for office roles; a
/// finance officer reads none of it and sees only the areas its grants open (FR-027).
async fn office_home(auth: &Auth, config: &Config, attention: &crate::homes::AttentionProviders, request: db::context::Request<'_>) -> Result<Response, Problem> {
    let actor = request.actor.clone();
    let now = now_utc(config);
    let today = school_today(&actor, now);
    let memberships = db::context::my_memberships(&request.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let data = if actor.role.is_office() {
        db::homes::office(&request, today, now).await.map_err(|e| auth.internal(e))?
    } else {
        db::homes::OfficeHome::default()
    };
    // 006 US5: the tuition figures for whoever may view tuition, the same as the follow-up page.
    let tuition = if may(&actor, Action::ViewTuition) {
        Some(crate::web::finance::follow_up::home_block(&request, auth).await?)
    } else {
        None
    };
    let tr = translator_for_actor(&actor);
    // 027 FR-028 to FR-033: the shared needs-attention cards, asked now for this viewer.
    let cards = attention.collect(&request, tr).await.map_err(|e| auth.internal(e))?;
    let badge = if actor.role.is_office() {
        db::notification_center::badge(&request).await.map_err(|e| auth.internal(e))?
    } else {
        0
    };
    let access = crate::homes::OfficeAccess::of(&actor);
    // 033 FR-026: the phone's day summary counts today's registers.
    let registers = if access.registers {
        Some(db::registers::day_states(&request.tx, today, today + chrono::Duration::days(1), now).await.map_err(|e| auth.internal(e))?)
    } else {
        None
    };
    let duties = crate::web::activities::supervisor::cards(&request, tr, now.timestamp_millis() as u64).await.map_err(|e| auth.internal(e))?;
    let accesses = if may(&actor, Action::ManageSupportGrants) {
        db::operator_access::of_school(&request.tx).await.map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    request.commit().await.map_err(|e| auth.internal(e))?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let person = crate::page::display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    let support_open = accesses
        .into_iter()
        .filter(|a| a.ended_at.is_none())
        .map(|a| {
            let line = tr.t_args("support-open-line", &i18n::Args::new().str("name", a.operator_email).str("reason", a.reason));
            let end = school_path(&actor.school.slug, format_args!("/{}/admin/support/{}/end", actor.role.as_str(), a.id));
            (line, end)
        })
        .collect();
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let mut v = crate::homes::office_view(&data, access, &person, &root, today, now, &fmt, tr);
    v.attention = crate::homes::attention_block(cards, tr);
    if let (Some(summary), Some(states)) = (v.summary.as_mut(), registers) {
        summary.registers = Some(crate::homes::register_meter(&states, &fmt, tr));
    }
    // The entrance scanner leads the band for those who may use it (027 FR-014).
    if let Some(scan) = crate::web::office::scan::entrance_action(&actor, tr) {
        v.actions.insert(0, crate::homes::BandAction { label: scan.label, icon: "camera", href: scan.href, variant: "sand" });
    }
    let page = OfficeHomePage {
        notification_badge: badge,
        notification_badge_label: fmt.digits(&badge.to_string()),
        notification_href: actor.role.is_office().then(|| crate::notification_center::base(&actor)),
        layout: layout_for_actor(&actor, tr, tr.t("home-title")),
        shell: Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        tuition,
        duties,
        support_open,
        tr,
        v,
    };
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn home(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    attention: Option<Extension<crate::homes::AttentionProviders>>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    // The family homes ask the relationship policy for their data (feature 001 T060).
    match request.actor.role {
        Role::Guardian => return crate::web::family::guardian_home(&auth, request, query.get("child").map(String::as_str), now_utc(&config), config.voice_live).await,
        Role::Student => return crate::web::family::student_home(&auth, request, now_utc(&config), config.voice_live).await,
        Role::Director | Role::Administrator | Role::FinanceOfficer => return office_home(&auth, &config, &attention.map(|Extension(a)| a).unwrap_or_default(), request).await,
        Role::Teacher => {}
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
    let tr = translator_for_actor(&actor);
    let outstanding = if actor.role.is_office() {
        Some(outstanding_home(&request, today, now, tr).await.map_err(|e| auth.internal(e))?)
    } else {
        None
    };
    let notices = if actor.role.is_office() || actor.role == Role::Teacher {
        recent_notices(&request, tr).await.map_err(|e| crate::inbox::problem(&auth, e))?
    } else {
        Vec::new()
    };
    let duties = crate::web::activities::supervisor::cards(&request, tr, now.timestamp_millis() as u64).await.map_err(|e| auth.internal(e))?;
    let voice_groups = crate::web::voice_lessons::teacher_links(&request, &auth, config.voice_live).await?;
    request.commit().await.map_err(|e| auth.internal(e))?;

    let queue: Vec<QueueRow> = queued.iter().map(|h| row_of(h, tr, &actor, true)).collect();
    let queue_href = if queued.is_empty() { String::new() } else { school_path(&actor.school.slug, format_args!("/{}/students", actor.role.as_str())) };
    let headers = axum::http::HeaderMap::new();
    let shell = Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path);
    let layout = layout_for_actor(&actor, tr, tr.t("home-title"));
    let areas = area_views(&actor, tr);
    let mut section_defs = sections(actor.role, &actor.permissions);
    // The API keeps its balances section; the web already links each authorised finance area.
    if !areas.is_empty() {
        section_defs.retain(|s| s.id != "balances");
    }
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
        fill_attendance_office(&mut sections, att, &actor, tr, is_coordinator);
    }
    if let Some((count, links)) = outstanding {
        fill_outstanding(&mut sections, count, links, &actor, today, tr);
    }
    fill_notices(&mut sections, notices, &actor, tr);
    if actor.role == Role::Teacher {
        fill_teacher_registers(&mut sections, &teacher_registers, &actor, today, tr);
    }
    let title = tr.t("home-title");
    let no_access = tr.t("home-no-access");
    let mut actions = Vec::new();
    if may(&actor, Action::ListStudents) {
        actions.push(HeaderAction {
            icon: "users".into(),
            label: tr.t("students-directory-title"),
            href: school_path(&actor.school.slug, format_args!("/{}/students", actor.role.as_str())),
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
    // 012 FR-022: the teacher's home opens on her next session, then her registers and notices.
    let order = |id: &str| ["next_session", "registers_due", "notices"].iter().position(|s| *s == id).unwrap_or(9);
    sections.sort_by_key(|s| order(s.id));
    let fmt = SchoolFormat::new(&actor.school, tr);
    let person = crate::page::display_name_for(tr.lang, actor.person_name_ar.as_deref(), actor.person_name_latin.as_deref());
    let greeting_key = if fmt.local(now).hour() < 12 { "home-greeting-morning" } else { "home-greeting-evening" };
    let date = format!("{} {}", tr.t(&format!("weekday-{}", today.weekday().number_from_monday())), fmt.date(today));
    // The whole display name, never its first word (015 FR-035): a compound name is not cut at a space.
    let greeting = tr.t_args(greeting_key, &Args::new().str("name", person));
    // 013 FR-013: a teacher who is ill finds "Report my absence" on the home itself, with its words.
    let band_actions = if may(&actor, Action::ReportAbsence) {
        vec![crate::homes::BandAction {
            label: tr.t("home-action-report-absence"),
            icon: "calendar",
            href: school_path(&actor.school.slug, "/teacher/absences/new"),
            variant: "sand",
        }]
    } else {
        Vec::new()
    };
    let response = render(
        StatusCode::OK,
        &TeacherHome { layout, tr, shell, title, actions, sections, areas, no_access, queue, queue_href, date, greeting, band_actions, duties, voice_groups },
        &headers,
    )?;
    Ok(no_store(response))
}

/// Fills the schedule sections of a home (feature 003 T115): `next_session` (teacher), `todays_groups` (director),
/// `timetable` (administrator) and `todays_classes` (student). The other sections are left as they are.
pub fn fill_schedule(sections: &mut [Section], home: &Home, actor: &db::context::Actor, tr: Translator) {
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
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
    is_coordinator: bool,
) {
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let cover_href = format!("{root}/cover");
    let num = |n: i64| fmt.digits(&n.to_string());
    for section in sections.iter_mut() {
        match section.id {
            "uncovered_sessions" | "cover_desk" => {
                if may(actor, Action::CoverDesk) || is_coordinator {
                    section.link_label = tr.t("home-open-cover-desk");
                    section.link_href = cover_href.clone();
                }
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
                            "{} · {}",
                            a.staff_name,
                            tr.t(&format!("absence-status-{}", a.status.as_str()))
                        ));
                    }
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
    today: NaiveDate,
    tr: Translator,
) {
    let root = school_path(&actor.school.slug, "/teacher");
    let fmt = SchoolFormat::new(&actor.school, tr);
    for section in sections.iter_mut() {
        if section.id == "registers_due" {
            section.link_label = tr.t("register-my-title");
            section.link_href = format!("{root}/registers");
            // Future sessions and closed cover windows cannot open a writable register.
            for item in items.iter().filter(|i| i.can_write && i.session.session_date <= today).take(6) {
                let badge = if item.cover { format!(" · {}", tr.t("cover-badge")) } else { String::new() };
                section.register_links.push(RegisterLink {
                    href: format!("{root}/sessions/{}/register", item.session.id),
                    primary: item.session.group_label.clone(),
                    secondary: format!(
                        "{} · {}{}",
                        fmt.date(item.session.session_date),
                        time_range(&fmt, item.session.start_time, item.session.end_time),
                        badge
                    ),
                    chip_kind: register_chip(item.status),
                    chip_label: tr.t(item.status.message_key()),
                });
            }
            section.has_content = !section.register_links.is_empty();
        }
    }
}

/// Start–end inside U+2066/U+2069 so Arabic text does not flip it to end–start (FR-037).
fn time_range(fmt: &SchoolFormat, start: NaiveTime, end: NaiveTime) -> String {
    format!("\u{2066}{}\u{2069}", fmt.digits(&format!("{}–{}", start.format("%H:%M"), end.format("%H:%M"))))
}

fn register_chip(status: RegisterState) -> &'static str {
    match status {
        RegisterState::Submitted => "present",
        RegisterState::InProgress => "late",
        RegisterState::Untouched => "unmarked",
    }
}

/// The outstanding queue uses `[from, to)`. Count before LIMIT, including unfinished registers due today.
async fn outstanding_home(
    request: &db::context::Request<'_>,
    today: NaiveDate,
    now: DateTime<Utc>,
    tr: Translator,
) -> db::Result<(i64, Vec<RegisterLink>)> {
    if !request.actor.role.is_office() {
        return Ok((0, Vec::new()));
    }
    let from = today - chrono::Duration::days(6);
    let to = today + chrono::Duration::days(1);
    let rows = request.tx.query_typed(
        "SELECT g.label, e.register_date, s.start_time, s.end_time, \
                EXISTS (SELECT 1 FROM attendance_marks m \
                    WHERE m.school_id = s.school_id AND m.register_id = r.id AND m.mark IS NOT NULL), \
                count(*) OVER () \
           FROM app.expected_registers($1, $2) e \
           JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
           JOIN groups g ON g.school_id = s.school_id AND g.id = e.group_id \
           JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
           LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
          WHERE coalesce(r.status::text, 'in_progress') <> 'submitted' \
          ORDER BY (e.due_at < $3) DESC, e.register_date DESC, g.label, s.start_time, e.session_id \
          LIMIT 5",
        &[
            (&from, db::tokio_postgres::types::Type::DATE),
            (&to, db::tokio_postgres::types::Type::DATE),
            (&now, db::tokio_postgres::types::Type::TIMESTAMPTZ),
        ],
    ).await?;
    let count = rows.first().map_or(Ok(0), |r| r.try_get(5))?;
    let fmt = SchoolFormat::new(&request.actor.school, tr);
    let href = school_path(&request.actor.school.slug, format_args!("/{}/registers/outstanding?from={from}&to={to}", request.actor.role.as_str()));
    let links = rows.iter().map(|r| {
        let date: NaiveDate = r.try_get(1)?;
        let start: NaiveTime = r.try_get(2)?;
        let end: NaiveTime = r.try_get(3)?;
        let marked: bool = r.try_get(4)?;
        let status = if marked { RegisterState::InProgress } else { RegisterState::Untouched };
        Ok(RegisterLink {
            href: href.clone(),
            primary: r.try_get(0)?,
            secondary: format!(
                "{} · {}",
                fmt.date(date),
                time_range(&fmt, start, end)
            ),
            chip_kind: register_chip(status),
            chip_label: tr.t(status.message_key()),
        })
    }).collect::<db::Result<Vec<_>>>()?;
    Ok((count, links))
}

fn fill_outstanding(
    sections: &mut [Section],
    count: i64,
    links: Vec<RegisterLink>,
    actor: &db::context::Actor,
    today: NaiveDate,
    tr: Translator,
) {
    if !actor.role.is_office() {
        return;
    }
    if let Some(section) = sections.iter_mut().find(|s| matches!(s.id, "missing_registers" | "registers_due")) {
        section.link_label = tr.t("home-open-outstanding");
        section.link_href = school_path(&actor.school.slug, format_args!("/{}/registers/outstanding?from={}&to={}",
            actor.role.as_str(),
            today - chrono::Duration::days(6),
            today + chrono::Duration::days(1)));
        section.has_content = count > 0;
        if count > 0 {
            section.lines.push(format!(
                "{}: {}",
                tr.t("section-missing-registers"),
                SchoolFormat::new(&actor.school, tr).digits(&count.to_string())
            ));
            section.register_links = links;
        }
    }
}

/// Reuse the inbox's live relationship scope, preferring received notices and falling back to sent
/// notices in the same bounded query. Child-specific items (038 requests, 040 notes) are never listed
/// here, for staff or families (005 FR-033); they have their own cards and lists. The notice detail rechecks this identical scope at read time.
pub async fn recent_notices(
    request: &db::context::Request<'_>,
    tr: Translator,
) -> Result<Vec<NoticeLink>, db::inbox::Refusal> {
    if !may(&request.actor, Action::ViewInbox) {
        return Ok(Vec::new());
    }
    let query = format!(
        "{}{} \
         , recent AS MATERIALIZED (SELECT * FROM readable r WHERE NOT archived \
             AND NOT EXISTS (SELECT FROM inbox_child_items ci WHERE ci.school_id = app.current_school_id() AND ci.notice_id = r.id)) \
         SELECT id, body, published_at, attribution_kind, attribution_label FROM recent \
         WHERE is_recipient OR (is_sender AND NOT EXISTS (SELECT FROM recent WHERE is_recipient)) \
         ORDER BY published_at DESC, id DESC LIMIT 5",
        include_str!("../../../db/src/inbox/access.sql"),
        include_str!("../../../db/src/inbox/read_notice.sql")
    );
    let rows = request.tx.query_typed(&query, &[]).await?;
    let fmt = SchoolFormat::new(&request.actor.school, tr);
    let root = school_path(&request.actor.school.slug, format_args!("/{}/inbox", request.actor.role.as_str()));
    rows.iter().map(|r| {
        let id: uuid::Uuid = r.try_get("id")?;
        let body: String = r.try_get("body")?;
        let at: DateTime<Utc> = r.try_get("published_at")?;
        let kind: String = r.try_get("attribution_kind")?;
        let by = if kind == "office" { tr.t("inbox-office") } else { r.try_get("attribution_label")? };
        Ok(NoticeLink {
            href: format!("{root}/notices/{id}"),
            primary: body.chars().take(120).collect(),
            secondary: format!("{by} · {}", fmt.datetime(at)),
        })
    }).collect()
}

pub fn fill_notices(
    sections: &mut [Section],
    notices: Vec<NoticeLink>,
    actor: &db::context::Actor,
    tr: Translator,
) {
    if !may(actor, Action::ViewInbox) {
        return;
    }
    if let Some(section) = sections.iter_mut().find(|s| matches!(s.id, "notices" | "office_inbox")) {
        section.link_href = school_path(&actor.school.slug, format_args!("/{}/inbox", actor.role.as_str()));
        section.link_label = tr.t("home-open-inbox");
        section.has_content = !notices.is_empty();
        section.notice_links = notices;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_links_use_the_chip_for_their_workflow_state() {
        assert_eq!(register_chip(RegisterState::Submitted), "present");
        assert_eq!(register_chip(RegisterState::InProgress), "late");
        assert_eq!(register_chip(RegisterState::Untouched), "unmarked");
    }
}
