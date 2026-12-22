//! Spotlight (feature 044, stage 1): gathers what this membership may open, has
//! [`domain::spotlight`] match and rank it, and says where each row goes. The web palette and
//! `GET /api/v1/m/{membershipId}/spotlight` both call [`run`] and only shape the answer.
//!
//! Every record comes from a directory read the role already has, and every task and page is listed
//! only when the role may open its destination, which checks again. Nothing here widens access
//! (FR-019).

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use db::context::Request;
use domain::spotlight::{self as engine, Input, Kind, Record, Task, Tier};
use domain::{Action, Role};
use i18n::Translator;
use uuid::Uuid;

use crate::page::{may, member};
use crate::render::SchoolFormat;
use crate::school_host::school_path;

/// The characters a query needs before records are read (FR-004).
pub const MIN_CHARS: usize = 2;
/// Records, tasks and pages shown before «عرض الكل» (FR-011).
const SHOWN: (usize, usize, usize) = (3, 3, 2);
/// shortcut: candidates read per kind; move the all-words filter into SQL when a school outgrows it.
const IDLE: usize = 4;
const CANDIDATES: i64 = 100;

#[derive(Debug, Default, Clone)]
pub struct Params {
    pub q: String,
    /// Choose a target for this task.
    pub task: Option<String>,
    /// `kind:uuid`: the tasks of one record.
    pub record: Option<String>,
    /// The pupil open in the client (context).
    pub student: Option<Uuid>,
    pub all: bool,
}

impl Params {
    pub fn read(query: &HashMap<String, String>) -> Params {
        let text = |k: &str| query.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        Params {
            q: text("q").map(|q| q.chars().take(80).collect()).unwrap_or_default(),
            task: text("task"),
            record: text("record"),
            student: text("student").and_then(|v| Uuid::parse_str(&v).ok()),
            all: query.get("all").is_some_and(|v| v == "true" || v == "1"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub screen: &'static str,
    pub id: Option<Uuid>,
    pub query: Vec<(&'static str, String)>,
    pub web_path: String,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    /// `record`, `task` or `page`.
    pub kind_of_row: &'static str,
    pub record_kind: Option<&'static str>,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: &'static str,
    pub best: bool,
    /// Pass back as `record` to browse the record's tasks.
    pub record: Option<String>,
    /// Pass `task` back to choose a target of this kind.
    pub needs: Option<&'static str>,
    pub task: Option<&'static str>,
    pub target: Option<Target>,
}

/// A replacement query offered for a part (stage 2, FR-009).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub q: String,
}

/// One recognised typed value (stage 2, FR-009): a client edits it by putting `without` or a
/// choice's `q` in the field, so no client parses anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// `date`, `amount` or `recipients`.
    pub kind: &'static str,
    pub label: String,
    /// Translated reason the value cannot be used as typed; the task rows are then withheld.
    pub problem: Option<String>,
    /// The query with this value removed.
    pub without: String,
    pub choices: Vec<Choice>,
}

#[derive(Debug, Default)]
pub struct Answer {
    pub rows: Vec<Row>,
    pub total: usize,
    pub suggestion: Option<String>,
    pub parts: Vec<Part>,
    /// The next school midnight when a date part is present; a client past it asks again (FR-013).
    pub valid_until: Option<DateTime<Utc>>,
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Student => "student",
        Kind::Guardian => "guardian",
        Kind::Staff => "staff",
        Kind::Group => "group",
        Kind::Session => "session",
        Kind::Receipt => "receipt",
        Kind::Notice => "notice",
    }
}

fn kind_of(word: &str) -> Option<Kind> {
    [Kind::Student, Kind::Guardian, Kind::Staff, Kind::Group, Kind::Session].into_iter().find(|k| kind_word(*k) == word)
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Student => "graduation-cap",
        Kind::Guardian => "users",
        Kind::Staff => "user",
        Kind::Group => "users",
        Kind::Session => "clock",
        Kind::Receipt => "receipt",
        Kind::Notice => "file-text",
    }
}

/// One task of the registry.
#[derive(Clone, Copy)]
struct Def {
    key: &'static str,
    target: Option<Kind>,
    icon: &'static str,
    screen: &'static str,
    /// Under `/s/{slug}/{role}/`; `{id}` is the target's.
    path: &'static str,
    roles: &'static [Role],
    attendance: bool,
}

const OFFICE: &[Role] = &[Role::Director, Role::Administrator];
const STAFF: &[Role] = &[Role::Director, Role::Administrator, Role::Teacher];
const TEACHER: &[Role] = &[Role::Teacher];
const GUARDIAN: &[Role] = &[Role::Guardian];
const WRITERS: &[Role] = &[Role::Director, Role::Teacher];
const FINANCE: &[Role] = &[Role::Director, Role::Administrator, Role::FinanceOfficer];

macro_rules! def {
    ($key:literal, $target:expr, $icon:literal, $screen:literal, $path:literal, $roles:expr, $att:literal) => {
        Def { key: $key, target: $target, icon: $icon, screen: $screen, path: $path, roles: $roles, attendance: $att }
    };
}

/// Every task, in the order of the idle shortcuts: attendance and notes for teaching, payment and
/// receipts for finance, progress and messages for families, enrolment and school work for the
/// office (FR-011). A new school workflow adds its row here (FR-006).
const TASKS: &[Def] = &[
    def!("register", Some(Kind::Session), "clipboard-check", "register", "sessions/{id}/register", STAFF, true),
    def!("attendance", Some(Kind::Student), "clipboard-check", "student_attendance", "students/{id}/attendance", STAFF, true),
    def!("note", Some(Kind::Student), "pencil", "behaviour_compose", "behaviour-notes/new?students={id}", WRITERS, false),
    def!("pay", Some(Kind::Student), "wallet", "payer", "finance/tuition/payers", FINANCE, false),
    def!("receipts", Some(Kind::Student), "receipt", "payer", "finance/tuition/payers", FINANCE, false),
    def!("child-progress", Some(Kind::Student), "book-open", "family_progress", "family/progress/{id}", GUARDIAN, false),
    def!("child-attendance", Some(Kind::Student), "clipboard-check", "family_attendance", "child/{id}/attendance", GUARDIAN, true),
    def!("child-timetable", Some(Kind::Student), "calendar", "family_week", "child/{id}/schedule", GUARDIAN, false),
    def!("enrol", None, "user-plus", "enrol_student", "students/new", OFFICE, false),
    def!("presence", Some(Kind::Student), "bell", "presence_compose", "students/{id}/presence/new", OFFICE, false),
    def!("guardians", Some(Kind::Student), "phone", "student_guardians", "students/{id}?tab=guardians", OFFICE, false),
    def!("progress", Some(Kind::Student), "book-open", "student_progress", "students/{id}/progress", STAFF, false),
    def!("timetable", Some(Kind::Student), "calendar-days", "student_timetable", "students/{id}/timetable", STAFF, false),
    def!("guardian-record", Some(Kind::Guardian), "phone", "guardian", "guardians/{id}", OFFICE, false),
    def!("staff-record", Some(Kind::Staff), "calendar-days", "staff_member", "office/staff/{id}", OFFICE, false),
    def!("roster", Some(Kind::Group), "users", "group", "office/groups/{id}", OFFICE, false),
    def!("my-roster", Some(Kind::Group), "users", "group", "groups/{id}", TEACHER, false),
    def!("extra-session", Some(Kind::Group), "calendar", "extra_session_form", "extra-sessions/new?group={id}", TEACHER, false),
    def!("group-presence", Some(Kind::Group), "bell", "presence_group", "presence/groups/{id}", OFFICE, false),
];

/// The tasks this person may be offered, with their localised words.
fn defs(req: &Request<'_>) -> Vec<Def> {
    let actor = &req.actor;
    let mut defs: Vec<Def> = TASKS
        .iter()
        .filter(|d| d.roles.contains(&actor.role))
        .filter(|d| match d.key {
            "pay" | "receipts" => may(actor, Action::ViewTuition),
            "enrol" => may(actor, Action::WriteStudents),
            "guardians" | "guardian-record" => may(actor, Action::SearchGuardians),
            "staff-record" => may(actor, Action::ViewStaffDirectory),
            "roster" => may(actor, Action::ViewGroups),
            _ => true,
        })
        .copied()
        .collect();
    // The office starts with enrolment (FR-011); everyone else keeps the order of `TASKS`.
    if matches!(actor.role, Role::Director | Role::Administrator) {
        defs.sort_by_key(|d| d.key != "enrol");
    }
    defs
}

/// A record found, with what its rows show and where it opens.
struct Found {
    kind: Kind,
    id: Uuid,
    name: String,
    detail: String,
    /// The digits behind `detail` (school number, phone), for matching.
    numbers: String,
    screen: &'static str,
    path: String,
}

/// The words of the query to narrow the directory reads with, and whether any of them is surely not a
/// task word. Those come first, longest first; a name may also look like a task word («علي», «على»).
fn name_words(q: &str, tasks: &[Task]) -> (Vec<String>, bool) {
    let task_words: Vec<String> = tasks.iter().flat_map(|t| engine::words(&format!("{} {}", t.title, t.aliases))).collect();
    let task_like = |w: &String| task_words.iter().any(|t| t.starts_with(w.as_str()));
    let mut words = engine::words(q);
    words.sort_by_key(|w| (task_like(w), std::cmp::Reverse(w.chars().count())));
    let sure = words.first().is_some_and(|w| !task_like(w));
    (words, sure)
}

/// The records for a typed query: narrowed by the first word that finds a person. A class word finds
/// nobody, so the next is tried. When no word does (a misspelling, a class alone) the directories are
/// read unnarrowed, so the engine can still match or propose a spelling.
/// shortcut: that last read sees the first `CANDIDATES` of each kind; match in SQL when a school outgrows it.
async fn named_records(req: &Request<'_>, tr: Translator, words: &[String], sure: bool, wanted: Option<Kind>) -> db::Result<Vec<Found>> {
    for word in words.iter().take(3) {
        let found = records(req, tr, Some(word), wanted).await?;
        // Groups are never narrowed, so they say nothing about the word.
        if found.iter().any(|f| f.kind != Kind::Group) {
            return Ok(found);
        }
    }
    if sure || wanted.is_some() { records(req, tr, None, wanted).await } else { Ok(Vec::new()) }
}

/// The records of every kind this role may search, narrowed by `word` when there is one.
async fn records(req: &Request<'_>, tr: Translator, word: Option<&str>, wanted: Option<Kind>) -> db::Result<Vec<Found>> {
    let actor = &req.actor;
    let today = actor.school.today;
    let q = word.unwrap_or_default();
    let want = |k: Kind| wanted.is_none_or(|w| w == k);
    let mut out = Vec::new();
    if want(Kind::Student) {
        if actor.role == Role::Guardian {
            for child in db::relationships::family::guardian_children(&req.tx, actor.person_id, today).await? {
                out.push(Found {
                    kind: Kind::Student,
                    id: child.student_id,
                    name: names(child.name_ar.as_deref(), child.name_latin.as_deref()),
                    detail: String::new(),
                    numbers: String::new(),
                    screen: "child",
                    path: format!("child/{}", child.student_id),
                });
            }
        } else if let Some(page) = crate::students::directory(
            req,
            &crate::students::DirectoryQuery { q: q.to_string(), statuses: Vec::new(), attention: None, cursor: None, limit: Some(CANDIDATES) },
        )
        .await?
        {
            for h in page.hits {
                out.push(Found {
                    kind: Kind::Student,
                    id: h.student_id,
                    name: names(h.name_ar.as_deref(), h.name_latin.as_deref()),
                    detail: format!("\u{2066}{}\u{2069}", arabic::digits::localise_digits(&h.school_number, tr.digits)),
                    numbers: h.school_number.clone(),
                    screen: "student",
                    path: format!("students/{}", h.student_id),
                });
            }
        }
    }
    if want(Kind::Guardian)
        && let Some(page) = crate::students::guardian_directory(req, q, None, Some(CANDIDATES)).await?
    {
        for h in page.hits {
            out.push(Found {
                kind: Kind::Guardian,
                id: h.guardian_id,
                name: names(h.name_ar.as_deref(), h.name_latin.as_deref()),
                numbers: h.number.as_ref().map(|n| n.number_e164.clone()).unwrap_or_default(),
                detail: h.number.map(|n| format!("\u{2066}{}\u{2069}", arabic::digits::localise_digits(&n.number_e164, tr.digits))).unwrap_or_default(),
                screen: "guardian",
                path: format!("guardians/{}", h.guardian_id),
            });
        }
    }
    if want(Kind::Staff) && may(actor, Action::ViewStaffDirectory) {
        for directory in db::staff::Directory::ALL {
            let query = db::staff::Query { q: word.map(str::to_string), kind: None, active_on: None, directory: Some(directory), limit: CANDIDATES, offset: 0 };
            for r in db::staff::directory::list(&req.tx, &query, today).await? {
                out.push(Found {
                    kind: Kind::Staff,
                    id: r.id,
                    name: names(r.name_ar.as_deref(), r.name_latin.as_deref()),
                    detail: r.title.clone().unwrap_or_else(|| tr.t(&format!("staff-kind-{}", r.kind))),
                    numbers: String::new(),
                    screen: "staff_member",
                    path: format!("office/staff/{}", r.id),
                });
            }
        }
    }
    let teaches = actor.role == Role::Teacher;
    if want(Kind::Group) && (teaches || may(actor, Action::ViewGroups)) {
        let query = db::groups::GroupQuery { q: word.map(str::to_string), taught_by_person: teaches.then_some(actor.person_id), limit: CANDIDATES, ..Default::default() };
        // The label is matched again in Rust, with Arabic letter variants: ask SQL for every group.
        let query = db::groups::GroupQuery { q: None, ..query };
        for g in db::groups::list(&req.tx, &query, today).await? {
            out.push(Found {
                kind: Kind::Group,
                id: g.id,
                name: g.label.clone(),
                detail: g.programme_name.clone(),
                numbers: String::new(),
                screen: "group",
                path: if teaches { format!("groups/{}", g.id) } else { format!("office/groups/{}", g.id) },
            });
        }
    }
    Ok(out)
}

fn names(ar: Option<&str>, latin: Option<&str>) -> String {
    [ar, latin].into_iter().flatten().filter(|n| !n.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Today's lessons of the person (teacher) or of the school (office), and which one is on now.
async fn lessons(req: &Request<'_>, now: DateTime<Utc>) -> db::Result<(Vec<db::timetable::reads::SessionView>, Option<Uuid>)> {
    let actor = &req.actor;
    let today = actor.school.today;
    let mut sessions = match actor.role {
        Role::Teacher => db::timetable::reads::teacher_sessions(&req.tx, actor.person_id, today, today + Duration::days(1)).await?,
        Role::Director | Role::Administrator => db::timetable::reads::office_today(&req.tx, today).await?,
        _ => Vec::new(),
    };
    sessions.retain(|s| s.status != "cancelled" && s.date == today);
    let time = SchoolFormat::new(&actor.school, crate::page::translator_for_actor(actor)).local(now).time();
    // The lesson running now or about to start, else the latest one still waiting for its register.
    let current = (actor.role == Role::Teacher)
        .then(|| {
            sessions
                .iter()
                .find(|s| s.start <= time + Duration::minutes(15) && time <= s.end)
                .or_else(|| sessions.iter().filter(|s| s.end < time && s.status != "taught").max_by_key(|s| s.end))
                .map(|s| s.id)
        })
        .flatten();
    Ok((sessions, current))
}

pub async fn run(req: &Request<'_>, params: &Params, now: DateTime<Utc>) -> db::Result<Answer> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let today = actor.school.today;
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let q = params.q.trim();

    let defs = defs(req);
    let pages: Vec<crate::nav::Entry> = crate::nav::items(&member(actor), &actor.school.slug).into_iter().filter(|e| e.id != "home").collect();
    let text = |d: &Def| Task {
        title: tr.t(&format!("spotlight-task-{}", d.key)),
        aliases: tr.t(&format!("spotlight-alias-{}", d.key)),
        target: d.target,
        page: false,
        attendance: d.attendance,
    };
    let mut tasks: Vec<Task> = defs.iter().map(text).collect();
    tasks.extend(pages.iter().map(|p| Task {
        title: tr.t(p.label),
        aliases: tr.t(&format!("spotlight-alias-page-{}", p.id)),
        target: None,
        page: true,
        attendance: false,
    }));

    // Which records to read: one record, the targets of one task, the names typed, or the current lesson.
    let chosen = params.record.as_deref().and_then(|r| r.split_once(':')).and_then(|(k, id)| Some((kind_of(k)?, Uuid::parse_str(id).ok()?)));
    let picker = params.task.as_deref().and_then(|key| defs.iter().position(|d| d.key == key));
    let (words, sure) = name_words(q, &tasks);
    let typed_name = q.chars().count() >= MIN_CHARS && !words.is_empty();
    let (sessions, current_lesson) = lessons(req, now).await?;
    let current_group = sessions.iter().find(|s| Some(s.id) == current_lesson).map(|s| s.group_id);

    let mut found = if let Some((kind, id)) = chosen {
        records(req, tr, None, Some(kind)).await?.into_iter().filter(|f| f.id == id).collect()
    } else if let Some(i) = picker {
        named_records(req, tr, &words, sure, defs[i].target).await?
    } else if typed_name {
        named_records(req, tr, &words, sure, None).await?
    } else if params.student.is_some() {
        records(req, tr, None, None).await?
    } else {
        Vec::new()
    };
    found.extend(sessions.iter().map(|s| Found {
        kind: Kind::Session,
        id: s.id,
        name: s.group_label.clone(),
        detail: arabic::digits::localise_digits(&s.start.format("%H:%M").to_string(), tr.digits),
        numbers: String::new(),
        screen: "register",
        path: format!("sessions/{}/register", s.id),
    }));
    // With nothing typed, only the lesson and the open pupil give the shortcuts a target.
    let students: Vec<Uuid> = found.iter().filter(|f| f.kind == Kind::Student).map(|f| f.id).collect();
    let classes = db::spotlight::classes(&req.tx, &students, today).await?;
    let pending = |group: Uuid| sessions.iter().any(|s| s.group_id == group && s.status != "taught" && Some(s.group_id) == current_group);
    let current = |f: &Found| match f.kind {
        Kind::Student => params.student == Some(f.id) || classes.get(&f.id).is_some_and(|c| c.iter().any(|(g, _)| Some(*g) == current_group)),
        Kind::Group => Some(f.id) == current_group,
        Kind::Session => Some(f.id) == current_lesson,
        _ => false,
    };
    let engine_records: Vec<Record> = found
        .iter()
        .map(|f| {
            let groups = classes.get(&f.id).map(|c| c.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("، ")).unwrap_or_default();
            Record {
                // The pupil on screen stays a target of a task typed without a name.
                name: f.name.clone(),
                numbers: f.numbers.clone(),
                kind_words: format!("{} {groups}", tr.t(&format!("spotlight-kind-{}", kind_word(f.kind)))),
                kind: f.kind,
                current: current(f),
                pending: match f.kind {
                    Kind::Student => classes.get(&f.id).is_some_and(|c| c.iter().any(|(g, _)| pending(*g))),
                    Kind::Session => Some(f.id) == current_lesson && current_group.is_some_and(pending),
                    Kind::Group => pending(f.id),
                    _ => false,
                },
            }
        })
        .collect();
    let input = Input { records: engine_records, tasks };

    let mut ranked = match (chosen, picker) {
        (Some(_), _) => found
            .iter()
            .enumerate()
            .filter(|(_, f)| f.kind != Kind::Session || chosen.is_some_and(|(k, _)| k == Kind::Session))
            .flat_map(|(i, f)| defs.iter().enumerate().filter(move |(_, d)| d.target == Some(f.kind)).map(move |(j, _)| engine::Ranked { record: Some(i), task: Some(j), tier: Tier::Idle, score: 0 }))
            .collect(),
        (None, Some(task)) => {
            let kind = defs[task].target;
            let mut list: Vec<engine::Ranked> = if typed_name {
                engine::rank(q, &input).into_iter().filter(|r| r.task.is_none()).collect()
            } else {
                (0..found.len()).map(|i| engine::Ranked { record: Some(i), task: None, tier: Tier::Idle, score: 0 }).collect()
            };
            list.retain(|r| r.record.is_some_and(|i| Some(found[i].kind) == kind));
            for r in &mut list {
                r.task = Some(task);
            }
            list
        }
        (None, None) => {
            let mut list = engine::rank(q, &input);
            // Lessons are targets of tasks; they are not listed by their own name.
            list.retain(|r| r.task.is_some() || r.record.is_some_and(|i| found[i].kind != Kind::Session));
            list
        }
    };
    let suggestion = if ranked.is_empty() && !q.is_empty() && chosen.is_none() && picker.is_none() {
        engine::suggestion(q, &input)
    } else {
        None
    };

    let total = ranked.len();
    if !params.all && chosen.is_none() && picker.is_none() {
        let (mut records, mut actions, mut page_rows) = SHOWN;
        ranked.retain(|r| {
            let left = match r.task {
                None => &mut records,
                Some(j) if j >= defs.len() => &mut page_rows,
                Some(_) => &mut actions,
            };
            let keep = *left > 0;
            *left = left.saturating_sub(1);
            keep
        });
        // Before typing: the role's shortcuts only, four at most.
        if q.is_empty() {
            ranked.truncate(IDLE);
        }
    } else if picker.is_some() && !params.all {
        ranked.truncate(8);
    }

    // Who pays, only for the payment rows that are shown.
    let paying: Vec<Uuid> = ranked
        .iter()
        .filter(|r| r.task.is_some_and(|j| defs.get(j).is_some_and(|d| d.screen == "payer")))
        .filter_map(|r| r.record.map(|i| found[i].id))
        .collect();
    let payers = db::spotlight::payers(&req.tx, &paying, today).await?;

    let rows = ranked
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let record = r.record.map(|i| &found[i]);
            let detail = record.map(|f| {
                let groups = classes.get(&f.id).map(|c| c.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("، ")).unwrap_or_default();
                [tr.t(&format!("spotlight-kind-{}", kind_word(f.kind))), groups, f.detail.clone()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            });
            let best = n == 0 && !q.is_empty() && chosen.is_none() && picker.is_none();
            match r.task {
                None => {
                    let f = record.expect("a row without a task is a record");
                    let key = format!("{}:{}", kind_word(f.kind), f.id);
                    let browsable = defs.iter().any(|d| d.target == Some(f.kind));
                    Row {
                        id: key.clone(),
                        kind_of_row: "record",
                        record_kind: Some(kind_word(f.kind)),
                        title: f.name.clone(),
                        subtitle: detail,
                        icon: kind_icon(f.kind),
                        best,
                        record: browsable.then_some(key),
                        needs: None,
                        task: None,
                        target: Some(Target { screen: f.screen, id: Some(f.id), query: Vec::new(), web_path: format!("{root}/{}", f.path) }),
                    }
                }
                Some(j) if j >= defs.len() => {
                    let p = &pages[j - defs.len()];
                    Row {
                        id: format!("page:{}", p.id),
                        kind_of_row: "page",
                        record_kind: None,
                        title: input.tasks[j].title.clone(),
                        subtitle: Some(tr.t("spotlight-page")),
                        icon: p.icon,
                        best,
                        record: None,
                        needs: None,
                        task: None,
                        target: Some(Target { screen: "page", id: None, query: vec![("page", p.id.clone())], web_path: p.href.clone() }),
                    }
                }
                Some(j) => {
                    let d = &defs[j];
                    let target = match (d.target, record) {
                        (Some(_), None) => None,
                        (_, record) => Some(target_of(d, record, &payers, &root)),
                    };
                    Row {
                        id: record.map_or_else(|| format!("task:{}", d.key), |f| format!("task:{}:{}", d.key, f.id)),
                        kind_of_row: "task",
                        record_kind: record.map(|f| kind_word(f.kind)),
                        title: input.tasks[j].title.clone(),
                        subtitle: record
                            .map(|f| format!("{} · {}", f.name, detail.clone().unwrap_or_default()))
                            .or_else(|| d.target.map(|k| tr.t(&format!("spotlight-choose-{}", kind_word(k))))),
                        icon: d.icon,
                        best,
                        record: None,
                        needs: target.is_none().then(|| d.target.map(kind_word)).flatten(),
                        task: Some(d.key),
                        target,
                    }
                }
            }
        })
        .collect();
    Ok(Answer { rows, total, suggestion, parts: Vec::new(), valid_until: None })
}

fn target_of(d: &Def, record: Option<&Found>, payers: &HashMap<Uuid, Vec<Uuid>>, root: &str) -> Target {
    let id = record.map(|f| f.id);
    if d.screen == "payer"
        && let Some(student) = id
    {
        // One payer: straight to their account. Several or none: the person chooses (FR-016).
        return match payers.get(&student).map(Vec::as_slice) {
            Some([payer]) => Target { screen: "payer", id: Some(*payer), query: Vec::new(), web_path: format!("{root}/finance/tuition/payers/{payer}") },
            _ => Target { screen: "payers", id: None, query: vec![("studentId", student.to_string())], web_path: format!("{root}/finance/tuition/payers") },
        };
    }
    let path = id.map_or_else(|| d.path.to_string(), |id| d.path.replace("{id}", &id.to_string()));
    Target { screen: d.screen, id, query: Vec::new(), web_path: format!("{root}/{path}") }
}
