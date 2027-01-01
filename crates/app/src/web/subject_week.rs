//! One subject's week: a group, a teacher, a room or a student (feature 019; FR-001 to FR-008, FR-012;
//! 067 FR-014 to FR-018, FR-022 to FR-023; contracts/screens.md).
//!
//! All views share the unified `schedule::week_axis` scale calendar, compact `WeekNav`, and toolbar
//! `view_switch`. The access check and the existence check answer alike: an unknown id and an id
//! outside the viewer's reach are both the not-found page (FR-012), so a refusal says nothing about
//! what exists.

use std::collections::{HashMap, HashSet};

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{Duration, NaiveTime};
use db::context::Request;
use db::timetable::reads::{self, CalendarViewer, Filter, Reach, SessionView, Subject};
use domain::{Action, Decision, RelationshipCheck, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::url_encode;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name, member};
use crate::render::SchoolFormat;
use crate::schedule::{self, AxisInput, AxisMode, CellLinks, Name, SubjectLinks, WeekAxis, WeekLesson};
use crate::school_host::school_path;
use crate::ui::{HeaderAction, SessionMark, ToolbarSelect, WeekNav};
use crate::web::students::common::chrome;
use crate::web::teacher::schedule::window;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    let office = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{office}/groups/{{id}}/timetable"), get(group_week))
        .route(&format!("{office}/staff/{{id}}/timetable"), get(teacher_week))
        // `student_id`, like the record's own routes: one path segment keeps one parameter name.
        .route("/s/{slug}/{role}/students/{student_id}/timetable", get(student_week))
}

/// The subject's id from the path; a malformed id is the same not found as an unknown one.
fn subject_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("id").and_then(|id| Uuid::parse_str(id).ok()).ok_or_else(|| not_found(auth))
}

/// `/s/{slug}/{role}` of the request, from its path.
fn role_root(params: &HashMap<String, String>) -> String {
    school_path(params.get("slug").map_or("", String::as_str), format_args!("/{}", params.get("role").map_or("", String::as_str)))
}

async fn group_week(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, (config.now_ms)(), Subject::Group(id), Route::Office, query, format!("{root}/office/groups/{id}/timetable"), format!("{root}/office/groups/{id}")).await
}

async fn teacher_week(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, (config.now_ms)(), Subject::Teacher(id), Route::Office, query, format!("{root}/office/staff/{id}/timetable"), format!("{root}/office/staff/{id}")).await
}

async fn student_week(auth: Auth, State(config): State<Config>, Path(mut params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    if let Some(id) = params.remove("student_id") {
        params.insert("id".into(), id);
    }
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, (config.now_ms)(), Subject::Student(id), Route::Any, query, format!("{root}/students/{id}/timetable"), format!("{root}/students/{id}")).await
}

/// The room page is the room's week (research R5); its route is the calendar's `rooms/{id}`.
pub async fn room_week(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(auth, db, (config.now_ms)(), Subject::Room(id), Route::Office, query, format!("{root}/office/rooms/{id}"), format!("{root}/office/calendar?tab=rooms")).await
}

#[derive(Template)]
#[template(path = "schedule/subject_week.html")]
#[allow(dead_code)]
pub struct SubjectWeekPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    /// Names the draft on a draft view (FR-013), or the group's teacher/year on a published group view.
    pub subtitle: String,
    pub no_actions: Vec<HeaderAction>,
    pub back_href: String,
    /// The office's version dropdown inside `.wg-bar-start` when open drafts exist (067 FR-015).
    pub version_select: Option<ToolbarSelect>,
    pub nav: WeekNav,
    pub axis: WeekAxis,
    /// The subject is no longer active today: archived group or room, ended stint, not enrolled.
    pub inactive: bool,
    pub empty: bool,
    /// «إضافة حصة» target: pre-filled 066 new-lesson URL on published office subject views, or draft editor on drafts.
    pub add_href: String,
    /// True when `add_href` opens a draft editor rather than the live 066 new-lesson form.
    pub add_is_draft: bool,
    /// A group's week that holds today has no class today (027 FR-006).
    pub today_empty: bool,
    /// True on published office group, teacher, and room views when the viewer has `ManageSessionChanges`.
    pub manage: bool,
    pub preview_action: String,
    pub week: String,
    pub subject_pick: String,
    pub return_to: String,
    /// 067 FR-016: the success notice after an undo sent the office back to this week.
    pub notice: Option<String>,
    /// The change just made on this week: its undo address, empty when it can no longer be undone.
    pub done: Option<String>,
    pub client_id: String,
    pub digits: &'static str,
}

/// The same answer for an unknown subject and a refused one (FR-012).
pub fn not_found(auth: &Auth) -> Problem {
    auth.problem(ProblemCode::NotFound)
}

/// Whether the policy lets the actor open the subject's week today, with no query of its own (plan.md
/// "Performance Goals"): the office any subject; a teacher a group in their link set (the same rule as
/// `relationships::teacher::reaches_group`); a child's or a pupil's week passes here when the role may
/// have it and the student read re-checks the relationship in SQL (`family_week`). Nobody else.
pub fn may_view(actor: &db::context::Actor, subject: Subject, links: &LinkSet) -> bool {
    let school_id = actor.school_id;
    let (action, resource) = match subject {
        Subject::Group(group_id) => (Action::ViewGroupSchedule, Resource::Group { school_id, group_id }),
        Subject::Student(student_id) => (Action::ViewChildSchedule, Resource::Student { school_id, student_id }),
        Subject::Teacher(_) | Subject::Room(_) => (Action::ViewSchedule, Resource::School(school_id)),
    };
    match domain::can(&domain::Actor::Member(member(actor)), action, &resource) {
        Decision::Allow => true,
        Decision::Defer(RelationshipCheck::TeacherReachesGroup { group_id, .. }) => links.taught.contains(&group_id),
        Decision::Defer(
            RelationshipCheck::TeacherReachesStudent { .. } | RelationshipCheck::GuardianCanViewChild { .. } | RelationshipCheck::StudentOwnsRecord { .. },
        ) => matches!(subject, Subject::Student(_)),
        _ => false,
    }
}

/// How the student read checks the viewer's reach (`family_week`), by role.
fn reach_of(role: Role) -> Option<Reach> {
    match role {
        Role::Director | Role::Administrator => Some(Reach::Office),
        Role::Teacher => Some(Reach::Teacher),
        Role::Guardian => Some(Reach::Guardian),
        Role::Student => Some(Reach::Student),
        Role::FinanceOfficer => None,
    }
}

/// What the viewer may open from the cells, computed once per page (data-model.md "Link set"): the office
/// every group, teacher and room and the change page of an editable session; a teacher the groups they
/// teach today and the registers of their own sessions; families nothing.
pub struct LinkSet {
    root: String,
    office: bool,
    taught: HashSet<Uuid>,
    own_staff: HashSet<Uuid>,
}

impl LinkSet {
    pub async fn load(req: &Request<'_>, today: chrono::NaiveDate) -> db::Result<Self> {
        let actor = &req.actor;
        let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
        let office = matches!(actor.role, Role::Director | Role::Administrator);
        let (taught, own_staff) = if actor.role == Role::Teacher {
            let (groups, staff) = reads::teacher_links(&req.tx, actor.person_id, today).await?;
            (groups.into_iter().collect(), staff.into_iter().collect())
        } else {
            Default::default()
        };
        Ok(Self { root, office, taught, own_staff })
    }

    /// Whether `staff` is the actor's own record, as a teacher.
    pub fn is_own(&self, staff: Uuid) -> bool {
        self.own_staff.contains(&staff)
    }

    pub fn group(&self, id: Uuid, week: chrono::NaiveDate) -> Name {
        if self.office {
            Name::Link(format!("{}/office/groups/{id}/timetable?week={week}", self.root))
        } else if self.taught.contains(&id) {
            Name::Link(format!("{}/groups/{id}?week={week}", self.root))
        } else {
            Name::Plain
        }
    }

    fn office_link(&self, path: std::fmt::Arguments<'_>, week: chrono::NaiveDate) -> Name {
        if self.office { Name::Link(format!("{}/office/{path}?week={week}", self.root)) } else { Name::Plain }
    }

    /// The links of one cell on `subject`'s week starting `week`: each subject link opens the same week
    /// (FR-002), and the subject's own kind is not repeated (FR-008).
    pub fn cell(&self, subject: Subject, v: &SessionView, week: chrono::NaiveDate, ret: &str) -> CellLinks {
        let mut links = SubjectLinks {
            group: self.group(v.group_id, week),
            teacher: v.teacher_id.map_or(Name::Plain, |id| self.office_link(format_args!("staff/{id}/timetable"), week)),
            room: v.room_id.map_or(Name::Plain, |id| self.office_link(format_args!("rooms/{id}"), week)),
        };
        match subject {
            Subject::Group(_) => links.group = Name::Hidden,
            Subject::Teacher(_) => links.teacher = Name::Hidden,
            Subject::Room(_) => links.room = Name::Hidden,
            Subject::Student(_) => {}
        }
        // 027 FR-007: the office opens the one dated session page, coming back to this week.
        let primary = if self.office || v.teacher_id.is_some_and(|id| self.own_staff.contains(&id)) {
            crate::page::with_return(&format!("{}/sessions/{}/register", self.root, v.id), ret)
        } else {
            String::new()
        };
        CellLinks {
            primary,
            subjects: Some(links),
            left: self.office && v.needs_teacher == "teacher_ended",
            cancel: if self.office { schedule::cancel_link(v, &self.root, ret) } else { String::new() },
            ..CellLinks::default()
        }
    }
}

/// Who a route serves: `Office` routes live under `/office` and serve the director and the
/// administrator only (contracts "Web routes"); `Any` leaves the answer to the policy.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Office,
    Any,
}

/// The published week of `subject` (`base` is the page's own path, for the week links): refused and
/// unknown alike as not found, then the subject's sessions, its calendar and the unified scale axis.
pub async fn published(auth: Auth, db: Db, now_ms: u64, subject: Subject, route: Route, mut query: HashMap<String, String>, base: String, back_href: String) -> Result<Response, Problem> {
    crate::web::teacher::schedule::dated(&mut query);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (today, heading) = reads::subject_heading(&req.tx, subject, &req.actor.school.timezone).await.map_err(|e| auth.internal(e))?;
    let Some(heading) = heading else { return Err(not_found(&auth)) };
    let links = LinkSet::load(&req, today).await.map_err(|e| auth.internal(e))?;
    let is_office = matches!(req.actor.role, Role::Director | Role::Administrator);
    if (route == Route::Office && !is_office) || !may_view(&req.actor, subject, &links) {
        return Err(not_found(&auth));
    }
    let actor = &req.actor;
    let name = display_name(heading.name_ar.as_deref(), heading.name_latin.as_deref());
    let kind = match subject {
        Subject::Group(_) => "group",
        Subject::Teacher(_) => "teacher",
        Subject::Room(_) => "room",
        Subject::Student(_) => "student",
    };
    let title = crate::page::translator_for_actor(actor).t_args(&format!("subject-week-title-{kind}"), &Args::new().str("name", name));
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    // US2: the office's open drafts, regular first. Other roles never read them and their `version` is
    // ignored (SC-006); an id that is not an open draft of this school is not found.
    let rows = if is_office { db::timetable::versions::list(&req.tx, None, None).await.map_err(|e| auth.internal(e))? } else { Vec::new() };
    let mut drafts: Vec<_> = rows.iter().filter(|t| t.status == "draft").collect();
    drafts.sort_by_key(|t| (t.kind != "regular", t.effective_from, t.id));
    let draft = match query.get("version").filter(|v| is_office && !v.is_empty() && v.as_str() != "published") {
        None => None,
        Some(v) => Some(*drafts.iter().find(|t| Uuid::parse_str(v).is_ok_and(|id| id == t.id)).ok_or_else(|| not_found(&auth))?),
    };
    let page_base = draft.map_or_else(|| base.clone(), |d| format!("{base}?version={}", d.id));
    let w = window(actor, tr, today, query.get("week").map(String::as_str), &page_base);
    let mode = AxisMode::parse(query.get("view").map(String::as_str));
    let open_day = query.get("day").map(String::as_str);
    let cluster = query.get("cluster").map(String::as_str);

    let subtitle = draft.map_or_else(String::new, |d| format!("{} · {}", tr.t("subject-week-draft"), tr.t_args("subject-week-draft-label", &Args::new().str("name", d.label.clone()).str("start", fmt.date(d.effective_from)))));
    let calendar = reads::week_calendar(&req, CalendarViewer::Subject(subject), w.from, w.to, None).await.map_err(|e| auth.internal(e))?;
    let views = match (draft, subject) {
        (Some(d), _) => draft_week(&req, &auth, &rows, d.id, subject, w.from, &calendar).await?,
        (None, Subject::Student(student)) => {
            let Some(reach) = reach_of(actor.role) else { return Err(not_found(&auth)) };
            let week = reads::family_week(&req.tx, actor.person_id, reach, student, today, w.from, w.to).await.map_err(|e| auth.internal(e))?;
            // The read re-checks reach: no reach is the same not-found answer as an unknown student.
            let Some(week) = week else { return Err(not_found(&auth)) };
            week.sessions
        }
        (None, Subject::Group(id)) => office(&req, &auth, w.from, w.to, Filter { group_id: Some(id), ..Filter::default() }).await?,
        (None, Subject::Teacher(id)) => office(&req, &auth, w.from, w.to, Filter { teacher_id: Some(id), ..Filter::default() }).await?,
        (None, Subject::Room(id)) => office(&req, &auth, w.from, w.to, Filter { room_id: Some(id), ..Filter::default() }).await?,
    };
    // 067 FR-018: office teacher view hatches hours outside recorded `staff_availability`.
    let unavailable = match subject {
        Subject::Teacher(id) if is_office => {
            let windows = db::staff::availability::list(&req.tx, id).await.map_err(|e| auth.internal(e))?;
            let tuples: Vec<(i16, NaiveTime, NaiveTime)> = windows.into_iter().map(|win| (win.weekday, win.start, win.end)).collect();
            schedule::unavailable_from_availability(&tuples)
        }
        _ => Vec::new(),
    };

    // Published office group, teacher, and room views use 066 lesson windows and drag-and-drop.
    let office_subject = is_office && draft.is_none() && !matches!(subject, Subject::Student(_));
    let can_manage_changes = office_subject && crate::page::may(actor, Action::ManageSessionChanges);
    let can_manage_timetable = crate::page::may(actor, Action::ManageTimetable);
    let office_root = school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()));
    let subject_pick = match subject {
        Subject::Group(id) => format!("group:{id}"),
        Subject::Teacher(id) => format!("teacher:{id}"),
        Subject::Room(id) => format!("room:{id}"),
        Subject::Student(_) => String::new(),
    };

    let mut here = format!("{page_base}{}week={}", schedule::query_sep(&page_base), w.from);
    if mode == AxisMode::Focus {
        here.push_str("&view=focus");
        if let Some(d) = open_day.filter(|d| matches!(*d, "1" | "2" | "3" | "4" | "5" | "6" | "7")) {
            here.push_str(&format!("&day={d}"));
        }
    }
    let encoded_here = url_encode(&here);

    // Holiday rows never become lesson cards; the calendar shades their day.
    let empty = !views.iter().any(|v| !v.is_holiday());
    // A student's two groups can meet at once (US1 scenario 3); a group, teacher or room clash is the
    // timetable editor's to show.
    let overlapping = if matches!(subject, Subject::Student(_)) { schedule::overlaps(&views) } else { HashSet::new() };
    let today_empty = matches!(subject, Subject::Group(_)) && (w.from..=w.to).contains(&w.today) && !views.iter().any(|v| v.date == w.today && !v.is_holiday());

    let lessons: Vec<WeekLesson> = views
        .iter()
        .filter(|v| !v.is_holiday())
        .map(|v| {
            let (card_group, card_teacher, card_room) = match subject {
                // FR-008: don't repeat the viewed subject's own name on its cards.
                Subject::Group(_) => {
                    let t = v.teacher_name.clone().unwrap_or_default();
                    let r = v.room_name.clone().unwrap_or_default();
                    if !t.is_empty() { (t, String::new(), r) } else if !r.is_empty() { (r, String::new(), String::new()) } else { (String::new(), String::new(), String::new()) }
                }
                Subject::Teacher(_) => (v.group_label.clone(), String::new(), v.room_name.clone().unwrap_or_default()),
                Subject::Room(_) => (v.group_label.clone(), v.teacher_name.clone().unwrap_or_default(), String::new()),
                Subject::Student(_) => (v.group_label.clone(), v.teacher_name.clone().unwrap_or_default(), v.room_name.clone().unwrap_or_default()),
            };
            let mut marks = schedule::session_marks(v);
            if is_office && v.needs_teacher == "teacher_ended" {
                marks.push(SessionMark::TeacherLeft);
            }
            if overlapping.contains(&v.id) {
                marks.push(SessionMark::Overlap);
            }
            let mark = marks.into_iter().map(|m| tr.t(m.key())).collect::<Vec<_>>().join(" · ");
            let href = if draft.is_some() {
                String::new()
            } else if office_subject {
                format!("{office_root}/timetable-lessons/{}?week={}&return_to={encoded_here}", v.id, w.from)
            } else {
                links.cell(subject, v, w.from, &here).primary
            };
            let movable = if can_manage_changes && (v.editable || !v.extra) {
                format!("{office_root}/timetable-lessons/{}/blocks?week={}", v.id, w.from)
            } else {
                String::new()
            };
            WeekLesson {
                id: v.id.to_string(),
                date: v.date,
                start: v.start,
                end: v.end,
                group: card_group,
                teacher: card_teacher,
                room: card_room,
                mark,
                cancelled: v.status == "cancelled",
                extra: v.extra,
                highlighted: false,
                href,
                movable,
            }
        })
        .collect();

    let axis = schedule::week_axis(
        AxisInput {
            from: w.from,
            now: today.and_time(NaiveTime::MIN),
            open: open_day,
            mode,
            recurring: false,
            cluster,
            unavailable: &unavailable,
            read_only: !can_manage_changes,
            base: &page_base,
            calendar: &calendar,
            hours: &[],
            lessons: &lessons,
            places: &[],
        },
        tr,
        &fmt,
    );

    let (is_current, month_tag) = schedule::compact_week_meta(w.from, w.today, tr, &fmt);
    let nav_base = if mode == AxisMode::Focus {
        format!("{page_base}{}view=focus", schedule::query_sep(&page_base))
    } else {
        page_base.clone()
    };
    let nav_sep = schedule::query_sep(&nav_base);
    let nav = WeekNav {
        label: w.label,
        previous: format!("{nav_base}{nav_sep}week={}", w.from - Duration::days(7)),
        next: format!("{nav_base}{nav_sep}week={}", w.from + Duration::days(7)),
        current: nav_base,
        is_current,
        month_tag,
    };

    // 067 FR-015: version dropdown in `.wg-bar-start` for any office subject view when drafts exist.
    let version_select = if is_office && !drafts.is_empty() {
        let mut keep = vec![("week".into(), w.from.to_string())];
        if mode == AxisMode::Focus {
            keep.push(("view".into(), "focus".into()));
            keep.push(("day".into(), axis.selected_day.to_string()));
        }
        let options = std::iter::once(("published".into(), tr.t("subject-week-in-force")))
            .chain(drafts.iter().map(|d| {
                (
                    d.id.to_string(),
                    tr.t_args("subject-week-draft-label", &Args::new().str("name", d.label.clone()).str("start", fmt.date(d.effective_from))),
                )
            }))
            .collect();
        Some(ToolbarSelect {
            name: "version".into(),
            label: tr.t("subject-week-version-label"),
            action: base.clone(),
            keep,
            options,
            groups: Vec::new(),
            selected: draft.map_or_else(|| "published".into(), |d| d.id.to_string()),
            test_id: "version-select".into(),
        })
    } else {
        None
    };

    // 067 FR-017: pre-fill the viewed group/teacher/room on «إضافة حصة» for published office views.
    let (add_href, add_is_draft) = if office_subject && heading.active && (can_manage_changes || can_manage_timetable) {
        (format!("{office_root}/timetable-lessons/new?week={}&subject={}&return_to={encoded_here}", w.from, url_encode(&subject_pick)), false)
    } else if empty && is_office && heading.active && can_manage_timetable {
        let preset = match subject {
            Subject::Group(id) => Some(format!("group={id}")),
            Subject::Teacher(id) => Some(format!("teacher={id}")),
            _ => None,
        };
        match preset {
            Some(preset) => {
                let tt_root = format!("{office_root}/timetables");
                let href = match draft.or(drafts.first().copied()) {
                    Some(d) => format!("{tt_root}/{}?new=1&{preset}#slot-sheet", d.id),
                    None => format!("{tt_root}/versions?prepare=1"),
                };
                (href, true)
            }
            None => (String::new(), false),
        }
    } else {
        (String::new(), false)
    };

    // 027 view 7: a group's week names its teacher and returns to the group with a labelled button, not an arrow.
    let (subtitle, mut no_actions, back_href) = if matches!(subject, Subject::Group(_)) {
        let teacher = views.iter().find(|v| !v.is_holiday()).and_then(|v| v.teacher_name.clone()).unwrap_or_default();
        let year = match subject {
            Subject::Group(id) => db::groups::get(&req.tx, id, today).await.map_err(|e| auth.internal(e))?.map(|g| g.period_label()).unwrap_or_default(),
            _ => String::new(),
        };
        let subtitle = if !subtitle.is_empty() { subtitle } else if year.is_empty() { teacher } else if teacher.is_empty() { year } else { format!("{teacher} · {year}") };
        (subtitle, vec![HeaderAction { href: back_href, icon: "arrow-left".into(), label: tr.t("groups-back-to-group") }], String::new())
    } else {
        (subtitle, Vec::new(), back_href)
    };
    if office_subject && heading.active && (can_manage_changes || can_manage_timetable) && !add_href.is_empty() {
        no_actions.push(HeaderAction { href: add_href.clone(), icon: "plus".into(), label: tr.t("timetable-slot-add") });
    }

    let return_to = if mode == AxisMode::Focus {
        format!("{page_base}{}week={}&view=focus&day={}", schedule::query_sep(&page_base), w.from, axis.selected_day)
    } else {
        here
    };
    let done = match query.get("done").filter(|_| can_manage_changes).and_then(|v| Uuid::parse_str(v).ok()) {
        Some(id) => db::timetable_changes::list::get(&req, id).await.map_err(|e| auth.internal(e))?.map(|c| if c.can_undo { format!("{office_root}/timetable-changes/{}/undo", c.id) } else { String::new() }),
        None => None,
    };
    let notice = (can_manage_changes && query.get("notice").is_some_and(|n| n == "undone")).then(|| tr.t("change-undone"));
    let page = SubjectWeekPage {
        layout,
        tr,
        shell,
        title,
        subtitle,
        no_actions,
        back_href,
        version_select,
        nav,
        axis,
        inactive: !heading.active,
        empty,
        add_href,
        add_is_draft,
        today_empty,
        manage: can_manage_changes,
        preview_action: format!("{office_root}/timetable-changes/preview"),
        week: w.from.to_string(),
        subject_pick,
        return_to,
        notice,
        done,
        client_id: uuid_v7(now_ms).to_string(),
        digits: if actor.school.digit_system == "arab" { "arab" } else { "latn" },
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The subject's week as `draft` would lay it out (US2; research R4): plain cells, with no session behind
/// them, so no status, marks or action.
async fn draft_week(req: &Request<'_>, auth: &Auth, rows: &[db::timetable::versions::TimetableRow], draft: Uuid, subject: Subject, from: chrono::NaiveDate, calendar: &[reads::CalendarDay]) -> Result<Vec<SessionView>, Problem> {
    use crate::timetable::{Narrow, project_week, week_versions};
    let slots = db::timetable::slots::list_many(&req.tx, &week_versions(rows, Some(draft), from)).await.map_err(|e| auth.internal(e))?;
    let enrolments = match subject {
        Subject::Student(id) => db::groups::enrolments_for_student(&req.tx, id).await.map_err(|e| auth.internal(e))?,
        _ => Vec::new(),
    };
    let narrow = match subject {
        Subject::Group(id) => Narrow::Group(id),
        Subject::Teacher(id) => Narrow::Teacher(id),
        Subject::Room(id) => Narrow::Room(id),
        Subject::Student(_) => Narrow::Student(&enrolments),
    };
    Ok(project_week(rows, Some(draft), &slots, calendar, from, Some(&narrow))
        .into_iter()
        .map(|(date, s)| SessionView {
            id: s.id,
            group_id: s.group_id,
            group_label: s.group_label,
            date,
            start: s.start_time,
            end: s.end_time,
            status: "scheduled".into(),
            cancel_reason: None,
            cancel_note: None,
            holiday_label: None,
            room_id: s.room_id,
            room_name: s.room_name,
            teacher_id: s.teacher_id,
            teacher_name: s.teacher_name,
            extra: false,
            extra_info: None,
            has_slot: false,
            usual_start: None,
            usual_end: None,
            usual_room_id: None,
            usual_room_name: None,
            usual_teacher_id: None,
            usual_teacher_name: None,
            needs_teacher: "none".into(),
            editable: false,
            cover: false,
            moved_from: None,
        })
        .collect())
}

async fn office(req: &Request<'_>, auth: &Auth, from: chrono::NaiveDate, to: chrono::NaiveDate, filter: Filter) -> Result<Vec<SessionView>, Problem> {
    reads::office_sessions(&req.tx, from, to, &filter).await.map_err(|e| auth.internal(e))
}
