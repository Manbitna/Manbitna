//! One subject's week: a group, a teacher, a room or a student (feature 019; FR-001 to FR-008, FR-012;
//! contracts/timetable-views.md "Web routes"; data-model.md "Subject week", "Link set").
//!
//! The routes are added per story; each one resolves its subject and calls [`published`]. The access
//! check and the existence check answer alike: an unknown id and an id outside the viewer's reach are
//! both the not-found page (FR-012), so a refusal says nothing about what exists.

use std::collections::{HashMap, HashSet};

use askama::Template;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::timetable::reads::{self, CalendarViewer, Filter, Reach, SessionView, Subject};
use domain::{Action, Decision, RelationshipCheck, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, member};
use crate::render::SchoolFormat;
use crate::schedule::{self, CellLinks, Name, SubjectLinks};
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab, WeekGrid};
use crate::web::students::common::chrome;
use crate::web::teacher::schedule::window;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    let office = "/s/{slug}/{role}/office";
    Router::new()
        .route(
            &format!("{office}/groups/{{id}}/timetable"),
            get(group_week),
        )
        .route(
            &format!("{office}/staff/{{id}}/timetable"),
            get(teacher_week),
        )
        // `student_id`, like the record's own routes: one path segment keeps one parameter name.
        .route(
            "/s/{slug}/{role}/students/{student_id}/timetable",
            get(student_week),
        )
}

/// The subject's id from the path; a malformed id is the same not found as an unknown one.
fn subject_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("id")
        .and_then(|id| Uuid::parse_str(id).ok())
        .ok_or_else(|| not_found(auth))
}

/// `/s/{slug}/{role}` of the request, from its path.
fn role_root(params: &HashMap<String, String>) -> String {
    school_path(
        params.get("slug").map_or("", String::as_str),
        format_args!("/{}", params.get("role").map_or("", String::as_str)),
    )
}

async fn group_week(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(
        auth,
        db,
        Subject::Group(id),
        Route::Office,
        query,
        format!("{root}/office/groups/{id}/timetable"),
        format!("{root}/office/groups/{id}"),
    )
    .await
}

async fn teacher_week(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(
        auth,
        db,
        Subject::Teacher(id),
        Route::Office,
        query,
        format!("{root}/office/staff/{id}/timetable"),
        format!("{root}/office/staff/{id}"),
    )
    .await
}

async fn student_week(
    auth: Auth,
    Path(mut params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    if let Some(id) = params.remove("student_id") {
        params.insert("id".into(), id);
    }
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(
        auth,
        db,
        Subject::Student(id),
        Route::Any,
        query,
        format!("{root}/students/{id}/timetable"),
        format!("{root}/students/{id}"),
    )
    .await
}

/// The room page is the room's week (research R5); its route is the calendar's `rooms/{id}`.
pub async fn room_week(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = subject_id(&auth, &params)?;
    let root = role_root(&params);
    published(
        auth,
        db,
        Subject::Room(id),
        Route::Office,
        query,
        format!("{root}/office/rooms/{id}"),
        format!("{root}/office/calendar?tab=rooms"),
    )
    .await
}

#[derive(Template)]
#[template(path = "schedule/subject_week.html")]
#[allow(dead_code)]
pub struct SubjectWeekPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    /// Names the draft on a draft view (FR-013), empty otherwise.
    pub subtitle: String,
    pub no_actions: Vec<HeaderAction>,
    pub back_href: String,
    /// The office's switch between the timetable in force and each open draft; empty for other roles.
    pub versions: Vec<Tab>,
    /// The subject is no longer active today: archived group or room, ended stint, not enrolled.
    pub inactive: bool,
    pub empty: bool,
    /// A group's week that holds today has no class today (027 FR-006).
    pub today_empty: bool,
    pub grid: WeekGrid,
    /// A group's published week laid out as the mockup's view 7 (027): occupied intervals only.
    pub group_week: Option<GroupWeek>,
}

pub struct GroupWeekRow {
    pub time: String,
    pub cells: Vec<Vec<GroupLesson>>,
}

pub struct GroupLesson {
    pub time: String,
    pub group: String,
    pub room: String,
    pub room_href: Option<String>,
    pub teacher: String,
    pub teacher_href: Option<String>,
    pub href: String,
    pub cancelled: bool,
    pub marks: Vec<String>,
}

pub struct GroupWeek {
    pub days: Vec<crate::web::office::timetable::OverviewDay>,
    pub rows: Vec<GroupWeekRow>,
    pub nav: crate::ui::WeekNav,
    pub range: String,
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
        Subject::Group(group_id) => (
            Action::ViewGroupSchedule,
            Resource::Group {
                school_id,
                group_id,
            },
        ),
        Subject::Student(student_id) => (
            Action::ViewChildSchedule,
            Resource::Student {
                school_id,
                student_id,
            },
        ),
        Subject::Teacher(_) | Subject::Room(_) => {
            (Action::ViewSchedule, Resource::School(school_id))
        }
    };
    match domain::can(&domain::Actor::Member(member(actor)), action, &resource) {
        Decision::Allow => true,
        Decision::Defer(RelationshipCheck::TeacherReachesGroup { group_id, .. }) => {
            links.taught.contains(&group_id)
        }
        Decision::Defer(
            RelationshipCheck::TeacherReachesStudent { .. }
            | RelationshipCheck::GuardianCanViewChild { .. }
            | RelationshipCheck::StudentOwnsRecord { .. },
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
        Ok(Self {
            root,
            office,
            taught,
            own_staff,
        })
    }

    pub fn group(&self, id: Uuid, week: chrono::NaiveDate) -> Name {
        if self.office {
            Name::Link(format!(
                "{}/office/groups/{id}/timetable?week={week}",
                self.root
            ))
        } else if self.taught.contains(&id) {
            Name::Link(format!("{}/groups/{id}?week={week}", self.root))
        } else {
            Name::Plain
        }
    }

    fn office_link(&self, path: std::fmt::Arguments<'_>, week: chrono::NaiveDate) -> Name {
        if self.office {
            Name::Link(format!("{}/office/{path}?week={week}", self.root))
        } else {
            Name::Plain
        }
    }

    /// The links of one cell on `subject`'s week starting `week`: each subject link opens the same week
    /// (FR-002), and the subject's own kind is not repeated (FR-008).
    pub fn cell(
        &self,
        subject: Subject,
        v: &SessionView,
        week: chrono::NaiveDate,
        ret: &str,
    ) -> CellLinks {
        let mut links = SubjectLinks {
            group: self.group(v.group_id, week),
            teacher: v.teacher_id.map_or(Name::Plain, |id| {
                self.office_link(format_args!("staff/{id}/timetable"), week)
            }),
            room: v.room_id.map_or(Name::Plain, |id| {
                self.office_link(format_args!("rooms/{id}"), week)
            }),
        };
        match subject {
            Subject::Group(_) => links.group = Name::Hidden,
            Subject::Teacher(_) => links.teacher = Name::Hidden,
            Subject::Room(_) => links.room = Name::Hidden,
            Subject::Student(_) => {}
        }
        // 027 FR-007: the office opens the one dated session page, coming back to this week.
        let primary = if self.office || v.teacher_id.is_some_and(|id| self.own_staff.contains(&id))
        {
            crate::page::with_return(&format!("{}/sessions/{}/register", self.root, v.id), ret)
        } else {
            String::new()
        };
        CellLinks {
            primary,
            subjects: Some(links),
            overlap: false,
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
/// unknown alike as not found, then the subject's sessions, its calendar and the cells' links.
pub async fn published(
    auth: Auth,
    db: Db,
    subject: Subject,
    route: Route,
    query: HashMap<String, String>,
    base: String,
    back_href: String,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (today, heading) = reads::subject_heading(&req.tx, subject, &req.actor.school.timezone)
        .await
        .map_err(|e| auth.internal(e))?;
    let Some(heading) = heading else {
        return Err(not_found(&auth));
    };
    let links = LinkSet::load(&req, today)
        .await
        .map_err(|e| auth.internal(e))?;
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
    let title = crate::page::translator_for_actor(actor).t_args(
        &format!("subject-week-title-{kind}"),
        &Args::new().str("name", name),
    );
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    // US2: the office's open drafts, regular first. Other roles never read them and their `version` is
    // ignored (SC-006); an id that is not an open draft of this school is not found.
    // Every version, not only the drafts: a draft lies over the timetable in force only on its own dates.
    let rows = if is_office {
        db::timetable::versions::list(&req.tx, None, None)
            .await
            .map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    let mut drafts: Vec<_> = rows.iter().filter(|t| t.status == "draft").collect();
    drafts.sort_by_key(|t| (t.kind != "regular", t.effective_from, t.id));
    let draft = match query
        .get("version")
        .filter(|v| is_office && !v.is_empty() && v.as_str() != "published")
    {
        None => None,
        Some(v) => Some(
            *drafts
                .iter()
                .find(|t| Uuid::parse_str(v).is_ok_and(|id| id == t.id))
                .ok_or_else(|| not_found(&auth))?,
        ),
    };
    let page_base = draft.map_or_else(|| base.clone(), |d| format!("{base}?version={}", d.id));
    let w = window(
        actor,
        tr,
        today,
        query.get("week").map(String::as_str),
        &page_base,
    );
    let versions: Vec<Tab> = if drafts.is_empty() {
        Vec::new()
    } else {
        let in_force = Tab {
            label: tr.t("subject-week-in-force"),
            href: format!("{base}?week={}", w.from),
            selected: draft.is_none(),
            badge: String::new(),
        };
        std::iter::once(in_force)
            .chain(drafts.iter().map(|d| {
                Tab {
                    label: tr.t_args(
                        "subject-week-draft-label",
                        &Args::new()
                            .str("name", d.label.clone())
                            .str("start", fmt.date(d.effective_from)),
                    ),
                    // A draft that starts after the viewed week opens on its first week.
                    href: format!(
                        "{base}?version={}&week={}",
                        d.id,
                        w.from.max(d.effective_from)
                    ),
                    selected: draft.is_some_and(|x| x.id == d.id),
                    badge: String::new(),
                }
            }))
            .collect()
    };
    let subtitle = draft.map_or_else(String::new, |d| {
        format!(
            "{} · {}",
            tr.t("subject-week-draft"),
            tr.t_args(
                "subject-week-draft-label",
                &Args::new()
                    .str("name", d.label.clone())
                    .str("start", fmt.date(d.effective_from))
            )
        )
    });
    let calendar = reads::week_calendar(&req, CalendarViewer::Subject(subject), w.from, w.to, None)
        .await
        .map_err(|e| auth.internal(e))?;
    let views = match (draft, subject) {
        (Some(d), _) => draft_week(&req, &auth, &rows, d.id, subject, w.from, &calendar).await?,
        (None, Subject::Student(student)) => {
            let Some(reach) = reach_of(actor.role) else {
                return Err(not_found(&auth));
            };
            let week = reads::family_week(
                &req.tx,
                actor.person_id,
                reach,
                student,
                today,
                w.from,
                w.to,
            )
            .await
            .map_err(|e| auth.internal(e))?;
            // The read re-checks reach: no reach is the same not-found answer as an unknown student.
            let Some(week) = week else {
                return Err(not_found(&auth));
            };
            week.sessions
        }
        (None, Subject::Group(id)) => {
            office(
                &req,
                &auth,
                w.from,
                w.to,
                Filter {
                    group_id: Some(id),
                    ..Filter::default()
                },
            )
            .await?
        }
        (None, Subject::Teacher(id)) => {
            office(
                &req,
                &auth,
                w.from,
                w.to,
                Filter {
                    teacher_id: Some(id),
                    ..Filter::default()
                },
            )
            .await?
        }
        (None, Subject::Room(id)) => {
            office(
                &req,
                &auth,
                w.from,
                w.to,
                Filter {
                    room_id: Some(id),
                    ..Filter::default()
                },
            )
            .await?
        }
    };
    // Holiday rows never become cells: week_grid drops them and the calendar shades their day.
    let empty = !views.iter().any(|v| !v.is_holiday());
    // A student's two groups can meet at once (US1 scenario 3); a group, teacher or room clash is the
    // timetable editor's to show.
    let overlapping = if matches!(subject, Subject::Student(_)) {
        schedule::overlaps(&views)
    } else {
        HashSet::new()
    };
    let here = format!(
        "{page_base}{}week={}",
        if page_base.contains('?') { '&' } else { '?' },
        w.from
    );
    let today_empty = matches!(subject, Subject::Group(_))
        && (w.from..=w.to).contains(&w.today)
        && !views.iter().any(|v| v.date == w.today && !v.is_holiday());
    let grid = schedule::week_grid(
        &views,
        &calendar,
        w.from,
        w.today,
        query.get("day").map(String::as_str),
        &page_base,
        tr,
        &fmt,
        |v| CellLinks {
            overlap: overlapping.contains(&v.id),
            ..links.cell(subject, v, w.from, &here)
        },
    );
    // 027 view 7: a group's week names its teacher and returns to the group with a labelled button, not an arrow.
    let (subtitle, no_actions, back_href) = if matches!(subject, Subject::Group(_)) {
        let teacher = views
            .iter()
            .find(|v| !v.is_holiday())
            .and_then(|v| v.teacher_name.clone())
            .unwrap_or_default();
        let year = match subject {
            Subject::Group(id) => db::groups::get(&req.tx, id, today)
                .await
                .map_err(|e| auth.internal(e))?
                .map(|g| g.period_label())
                .unwrap_or_default(),
            _ => String::new(),
        };
        let subtitle = if !subtitle.is_empty() {
            subtitle
        } else if year.is_empty() {
            teacher
        } else if teacher.is_empty() {
            year
        } else {
            format!("{teacher} · {year}")
        };
        (
            subtitle,
            vec![HeaderAction {
                href: back_href,
                icon: "arrow-left".into(),
                label: tr.t("groups-back-to-group"),
            }],
            String::new(),
        )
    } else {
        (subtitle, Vec::new(), back_href)
    };
    let group_week = if matches!(subject, Subject::Group(_)) && draft.is_none() {
        use crate::web::office::timetable::{OverviewDay, day_name, occupied_intervals, span};
        let real: Vec<&SessionView> = views.iter().filter(|v| !v.is_holiday()).collect();
        let order = WeekGrid::weekdays(&actor.school.weekend_days);
        let dates: Vec<chrono::NaiveDate> =
            (0..7).map(|i| w.from + chrono::Duration::days(i)).collect();
        let days = order
            .iter()
            .zip(&dates)
            .enumerate()
            .map(|(i, (d, date))| OverviewDay {
                weekday: *d,
                name: day_name(tr, *d),
                date: fmt.day_month(*date),
                reason: calendar
                    .get(i)
                    .map(|c| {
                        c.exceptions
                            .iter()
                            .map(|e| e.name.clone())
                            .collect::<Vec<_>>()
                            .join(" · ")
                    })
                    .unwrap_or_default(),
                is_today: *date == w.today,
            })
            .collect();
        let mut spans: Vec<_> = real.iter().map(|v| (v.start, v.end)).collect();
        let rows = occupied_intervals(&mut spans)
            .into_iter()
            .map(|(start, end)| GroupWeekRow {
                time: span(&fmt, start, end),
                cells: dates
                    .iter()
                    .map(|date| {
                        real.iter()
                            .filter(|v| v.date == *date && v.start >= start && v.start < end)
                            .map(|v| {
                                let cell = links.cell(subject, v, w.from, &here);
                                let link_of = |n: Option<&Name>| match n {
                                    Some(Name::Link(h)) => Some(h.clone()),
                                    _ => None,
                                };
                                GroupLesson {
                                    time: span(&fmt, v.start, v.end),
                                    group: v.group_label.clone(),
                                    room: v.room_name.clone().unwrap_or_default(),
                                    room_href: link_of(cell.subjects.as_ref().map(|l| &l.room)),
                                    teacher: v.teacher_name.clone().unwrap_or_default(),
                                    teacher_href: link_of(
                                        cell.subjects.as_ref().map(|l| &l.teacher),
                                    ),
                                    href: cell.primary,
                                    cancelled: v.status == "cancelled",
                                    marks: crate::schedule::session_marks(v)
                                        .iter()
                                        .map(|m| tr.t(m.key()))
                                        .collect(),
                                }
                            })
                            .collect()
                    })
                    .collect(),
            })
            .collect();
        Some(GroupWeek {
            days,
            rows,
            nav: grid.week.clone().unwrap_or_default(),
            range: grid
                .week
                .as_ref()
                .map(|n| n.label.clone())
                .unwrap_or_else(|| format!("{} – {}", fmt.date(w.from), fmt.date(w.to))),
        })
    } else {
        None
    };
    let page = SubjectWeekPage {
        layout,
        tr,
        shell,
        title,
        subtitle,
        no_actions,
        back_href,
        versions,
        inactive: !heading.active,
        empty,
        today_empty,
        grid,
        group_week,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The subject's week as `draft` would lay it out (US2; research R4): plain cells, with no session behind
/// them, so no status, marks or action.
async fn draft_week(
    req: &Request<'_>,
    auth: &Auth,
    rows: &[db::timetable::versions::TimetableRow],
    draft: Uuid,
    subject: Subject,
    from: chrono::NaiveDate,
    calendar: &[reads::CalendarDay],
) -> Result<Vec<SessionView>, Problem> {
    use crate::timetable::{Narrow, project_week, week_versions};
    let slots = db::timetable::slots::list_many(&req.tx, &week_versions(rows, Some(draft), from))
        .await
        .map_err(|e| auth.internal(e))?;
    let enrolments = match subject {
        Subject::Student(id) => db::groups::enrolments_for_student(&req.tx, id)
            .await
            .map_err(|e| auth.internal(e))?,
        _ => Vec::new(),
    };
    let narrow = match subject {
        Subject::Group(id) => Narrow::Group(id),
        Subject::Teacher(id) => Narrow::Teacher(id),
        Subject::Room(id) => Narrow::Room(id),
        Subject::Student(_) => Narrow::Student(&enrolments),
    };
    Ok(
        project_week(rows, Some(draft), &slots, calendar, from, Some(&narrow))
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
            })
            .collect(),
    )
}

async fn office(
    req: &Request<'_>,
    auth: &Auth,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
    filter: Filter,
) -> Result<Vec<SessionView>, Problem> {
    reads::office_sessions(&req.tx, from, to, &filter)
        .await
        .map_err(|e| auth.internal(e))
}
