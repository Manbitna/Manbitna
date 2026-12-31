//! Spotlight (feature 044): gathers what this membership may open, has [`domain::spotlight`] match
//! and rank it, and says where each row goes. The web palette and
//! `GET /api/v1/m/{membershipId}/spotlight` both call [`run`] and only shape the answer.
//!
//! Every record comes from a directory read the role already has, and every task and page is listed
//! only when the role may open its destination, which checks again. Nothing here widens access
//! (FR-019), and nothing is written: asking never records a mark, a payment or a draft (FR-018).
//!
//! Stage 2 reads the typed values first ([`domain::spotlight_values`]): a date, an amount, the
//! recipients of a message. The words left are matched as in stage 1; the rows are then narrowed to the
//! tasks that take every value, and expanded where a value names several targets (a pupil's lessons
//! on a date, a pupil's payers, the groups of a year). A value no row can take is returned as a part
//! with a problem and the rows are withheld: it is never dropped (FR-009).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use db::context::Request;
use db::tokio_postgres::Client;
use db::timetable::reads::SessionView;
use domain::inbox::GroupRecipients;
use domain::spotlight::{self as engine, Input, Kind, Record, Task, Tier};
use domain::spotlight_values::{self as values, Amount, Date, Read};
use domain::{Action, Resource, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::page::{may, member};
use crate::render::{SchoolFormat, amount_text};
use crate::school_host::school_path;

/// The characters a query needs before records are read (FR-004).
pub const MIN_CHARS: usize = 2;
/// Records, tasks and pages shown before «عرض الكل» (FR-011).
const SHOWN: (usize, usize, usize) = (3, 3, 2);
/// shortcut: candidates read per kind; move the all-words filter into SQL when a school outgrows it.
/// Before typing: four tiles on phones and four rows under them (FR-011).
const IDLE: usize = 8;
const CANDIDATES: i64 = 100;

#[derive(Debug, Default, Clone)]
pub struct Params {
    pub q: String,
    /// Choose a target for this task.
    pub task: Option<String>,
    /// The typed values the chooser keeps: what follows `:` in `task` (FR-009, FR-013).
    pub values: Option<String>,
    /// `kind:uuid`: the tasks of one record.
    pub record: Option<String>,
    /// The pupil open in the client (context).
    pub student: Option<Uuid>,
    pub all: bool,
    /// `roles=all`: every role of the person in this school (FR-023). Only clients that switch role
    /// before opening a row send it.
    pub all_roles: bool,
    /// `as=`: a chooser or a record's tasks under that one role.
    pub acting: Option<String>,
    /// `places=1` (051): the client knows the page ids that are new with the shorter menu. Installed apps do
    /// not, so they get only the ids they already open.
    pub places: bool,
    /// `write=1` (054 FR-014): the client can open «مراسلة» rows.
    pub write: bool,
    /// Set by the API, never by the query: the apps show no receipts yet (006), so they get no such task.
    pub no_receipts: bool,
}

impl Params {
    pub fn read(query: &HashMap<String, String>) -> Params {
        let text = |k: &str| query.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let task = text("task");
        let (task, values) = match task.as_deref().and_then(|t| t.split_once(':')) {
            Some((key, values)) => (Some(key.to_string()), Some(values.chars().take(100).collect())),
            None => (task, None),
        };
        Params {
            q: text("q").map(|q| q.chars().take(80).collect()).unwrap_or_default(),
            task,
            values,
            record: text("record"),
            student: text("student").and_then(|v| Uuid::parse_str(&v).ok()),
            all: query.get("all").is_some_and(|v| v == "true" || v == "1"),
            all_roles: query.get("roles").is_some_and(|v| v == "all"),
            acting: text("as"),
            places: query.get("places").is_some_and(|v| v == "1"),
            write: query.get("write").is_some_and(|v| v == "1"),
            no_receipts: false,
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
    /// The task's key; on a row that `needs` a target, followed by `:` and the typed values the
    /// chooser keeps (a date, an amount, recipients).
    pub task: Option<String>,
    pub target: Option<Target>,
    /// How well it matched, which orders the rows of several roles.
    pub tier: Tier,
    /// `kind:uuid` of the record the row is or acts on (FR-011).
    pub subject: Option<String>,
    /// Set when the row belongs to another role than the request's: switch to it before opening.
    pub membership_id: Option<Uuid>,
    pub role_label: Option<String>,
    /// The child a family row is about, for `role_label`.
    pub child: Option<String>,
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
    /// `date`, `time`, `amount` or `recipients`.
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
/// Cancelling from a group or a teacher: how many records are read, and how many lessons each lists.
const CANCEL_RECORDS: usize = 3;
const CANCEL_LESSONS: usize = 4;
const WRITERS: &[Role] = &[Role::Director, Role::Teacher];
const FINANCE: &[Role] = &[Role::Director, Role::Administrator, Role::FinanceOfficer];

macro_rules! def {
    ($key:literal, $target:expr, $icon:literal, $screen:literal, $path:literal, $roles:expr, $att:literal) => {
        Def { key: $key, target: $target, icon: $icon, screen: $screen, path: $path, roles: $roles, attendance: $att }
    };
}

/// Every task, in the order of the idle shortcuts: attendance and notes for teaching, payment and
/// receipts for finance, progress and messages for families, enrolment and school work for the
/// office (FR-011). A new school workflow adds its row here (FR-006). The stage 2 tasks come last, so
/// the shortcuts before typing are those of stage 1.
const TASKS: &[Def] = &[
    def!("register", Some(Kind::Session), "clipboard-check", "register", "sessions/{id}/register", STAFF, true),
    def!("attendance", Some(Kind::Student), "clipboard-check", "student_attendance", "students/{id}/attendance", STAFF, true),
    def!("note", Some(Kind::Student), "pencil", "behaviour_compose", "behaviour-notes/new?students={id}", WRITERS, false),
    def!("pay", Some(Kind::Student), "wallet", "payer", "finance/tuition/payers", FINANCE, false),
    def!("receipts", Some(Kind::Student), "receipt", "payer", "finance/tuition/payers", FINANCE, false),
    def!("child-progress", Some(Kind::Student), "book-open", "family_progress", "family/progress/{id}", GUARDIAN, false),
    def!("child-attendance", Some(Kind::Student), "clipboard-check", "family_attendance", "child/{id}/attendance", GUARDIAN, true),
    def!("child-timetable", Some(Kind::Student), "calendar", "family_week", "child/{id}/schedule", GUARDIAN, false),
    def!("child-enquiry", Some(Kind::Student), "message-circle", "enquiry", "inbox/threads?child={id}#office-enquiry", GUARDIAN, false),
    def!("statement", None, "wallet", "statement", "statement", GUARDIAN, false),
    def!("enrol", None, "user-plus", "enrol_student", "students/new", OFFICE, false),
    def!("presence", Some(Kind::Student), "bell", "presence_compose", "students/{id}/presence/new", OFFICE, false),
    def!("guardians", Some(Kind::Student), "phone", "student_guardians", "students/{id}?tab=guardians", OFFICE, false),
    def!("progress", Some(Kind::Student), "book-open", "student_progress", "students/{id}/progress", STAFF, false),
    def!("timetable", Some(Kind::Student), "calendar-days", "student_timetable", "students/{id}/timetable", STAFF, false),
    def!("guardian-record", Some(Kind::Guardian), "phone", "guardian", "guardians/{id}", OFFICE, false),
    def!("staff-record", Some(Kind::Staff), "calendar-days", "staff_member", "office/staff/{id}", OFFICE, false),
    def!("write-guardian", Some(Kind::Guardian), "message-circle", "write_guardian", "conversations/write?person={id}&as=guardian", OFFICE, false),
    def!("write-staff", Some(Kind::Staff), "message-circle", "write_staff", "conversations/write?person={id}&as=staff", OFFICE, false),
    def!("roster", Some(Kind::Group), "users", "group", "office/groups/{id}", OFFICE, false),
    def!("my-roster", Some(Kind::Group), "users", "group", "groups/{id}", TEACHER, false),
    def!("extra-session", Some(Kind::Group), "calendar", "extra_session_form", "extra-sessions/new?group={id}", TEACHER, false),
    def!("group-presence", Some(Kind::Group), "bell", "presence_group", "presence/groups/{id}", OFFICE, false),
    // Stage 2 (FR-013 to FR-017). Cover and absence are the cover desk's: the office or the coordinator.
    // Cancelling opens 038's one confirmation (038 FR-052). From a group or a teacher it asks which lesson.
    def!("cancel-lesson", Some(Kind::Session), "calendar", "session_cancellation", "sessions/{id}/cancel", STAFF, false),
    def!("cancel-group-lesson", Some(Kind::Group), "calendar", "session_cancellation", "", STAFF, false),
    def!("cancel-teacher-lesson", Some(Kind::Staff), "calendar", "session_cancellation", "", OFFICE, false),
    def!("move-lesson", Some(Kind::Session), "calendar", "session_change", "office/timetable-lessons/{id}", OFFICE, false),
    def!("cover-lesson", Some(Kind::Staff), "user", "cover_options", "cover", STAFF, false),
    def!("teacher-absence", Some(Kind::Staff), "user", "report_absence", "absences/new?staff={id}", STAFF, false),
    def!("group-notice", Some(Kind::Group), "file-text", "compose", "inbox/compose?groups={id}", STAFF, false),
    def!("pupil-message", Some(Kind::Student), "file-text", "compose", "inbox/compose?student={id}&recipients=guardians", STAFF, false),
    def!("paper-print", None, "printer", "paper_print", "office/sheets#print", OFFICE, false),
    def!("paper-enter", None, "file-text", "paper_sheets", "office/sheets#sheets", OFFICE, false),
    // 064 FR-041: alone, or on a group or a teacher.
    def!("add-extra-lesson", None, "calendar", "new_lesson", "office/timetable-lessons/new", OFFICE, false),
    def!("change-timetable", None, "calendar-days", "office_week", "office/timetables", OFFICE, false),
    def!("add-group-lesson", Some(Kind::Group), "calendar", "new_lesson", "office/timetable-lessons/new", OFFICE, false),
    def!("add-teacher-lesson", Some(Kind::Staff), "calendar", "new_lesson", "office/timetable-lessons/new", OFFICE, false),
    def!("change-group-timetable", Some(Kind::Group), "calendar-days", "office_week", "office/timetables", OFFICE, false),
    def!("change-teacher-timetable", Some(Kind::Staff), "calendar-days", "office_week", "office/timetables", OFFICE, false),
];

/// The tasks that take a typed date (FR-013): attendance, timetables, changing and covering a lesson,
/// a teacher's absence.
fn dated(key: &str) -> bool {
    matches!(key, "register" | "attendance" | "timetable" | "child-timetable" | "staff-record" | "move-lesson" | "cover-lesson" | "teacher-absence")
        || cancels(key)
        || adds(key)
        || retimes(key)
}

/// Adding a lesson (064 FR-042): the one task that takes a typed time.
fn adds(key: &str) -> bool {
    matches!(key, "add-extra-lesson" | "add-group-lesson" | "add-teacher-lesson")
}

/// Changing a timetable (064 FR-043).
fn retimes(key: &str) -> bool {
    matches!(key, "change-timetable" | "change-group-timetable" | "change-teacher-timetable")
}

/// Cancelling a lesson, from the lesson itself, its group or its teacher (038 FR-052).
fn cancels(key: &str) -> bool {
    matches!(key, "cancel-lesson" | "cancel-group-lesson" | "cancel-teacher-lesson")
}

/// The key of a task's words and rows: a task offered alone or on several kinds of record reads the same.
fn words_key(key: &str) -> &str {
    match key {
        k if cancels(k) => "cancel-lesson",
        k if adds(k) => "add-extra-lesson",
        k if retimes(k) => "change-timetable",
        k => k,
    }
}

/// The tasks that take recipients (FR-017).
fn addressed(key: &str) -> bool {
    matches!(key, "group-notice" | "pupil-message")
}

/// A page the search offers.
struct Page {
    id: String,
    label: &'static str,
    icon: &'static str,
    href: String,
}

/// The pages this person may open (FR-019; 051 FR-023). With `places`, the tabs and administration rows of the
/// new menu under their new names, plus the old pages that have no place there; without it, exactly the ids the
/// installed apps know.
fn pages(actor: &db::context::Actor, places: bool) -> Vec<Page> {
    let who = member(actor);
    let old = crate::nav::items(&who, &actor.school.slug).into_iter().filter(|e| e.id != "home" && e.id != "admin");
    let as_page = |e: crate::nav::Entry| Page { id: e.id, label: e.label, icon: e.icon, href: e.href };
    if !places {
        return old.map(as_page).collect();
    }
    let chat = actor.group_chat || (actor.role.is_office() && actor.has_permission(domain::Permission::ManageRoles));
    let facts = crate::places::Facts { chat, suggestions: actor.suggestion_box, paper: actor.paper_teachers };
    let mut out: Vec<Page> = crate::places::openable(&who, &actor.school.slug, facts)
        .into_iter()
        .map(|(id, label, icon, href)| Page { id: id.to_string(), label, icon, href })
        .collect();
    let known: HashSet<String> = out.iter().map(|p| p.id.clone()).collect();
    // «البحث في الحصص» and «جدول المجموعة» are names of the day list and of a group now.
    out.extend(old.filter(|e| !known.contains(&e.id) && !matches!(e.id.as_str(), "sessions" | "group-week" | "calendar")).map(as_page));
    out
}

/// What a guardian may do beyond their children's pages, as on their home (FR-005).
#[derive(Default)]
struct Family {
    /// Someone's payer today, or billed before.
    pays: bool,
    /// The children they may write to the school about.
    asks_about: Vec<Uuid>,
}

impl Family {
    async fn load(req: &Request<'_>) -> db::Result<Family> {
        let actor = &req.actor;
        if actor.role != Role::Guardian {
            return Ok(Family::default());
        }
        let linked = crate::family::children(req, actor.school.today).await?;
        let pays = linked.iter().any(|c| c.is_payer)
            || db::tuition::reads::has_account(&req.tx, actor.person_id).await.map_err(|e| match e {
                db::tuition::TuitionError::Db(e) => e,
                other => db::Error::Data(other.to_string()),
            })?;
        let asks_about = match may(actor, Action::ViewInbox) {
            true => match db::inbox::question_children(req).await {
                Ok(children) => children.into_iter().map(|c| c.id).collect(),
                Err(db::inbox::Refusal::Db(e)) => return Err(e),
                Err(_) => Vec::new(),
            },
            false => Vec::new(),
        };
        Ok(Family { pays, asks_about })
    }
}

/// The page that a family task opens for a named child: listed once, as the task (FR-011).
fn page_task(page: &str) -> Option<&'static str> {
    match page {
        "attendance" => Some("child-attendance"),
        "children-timetable" => Some("child-timetable"),
        _ => None,
    }
}

/// The tasks this person may be offered, with their localised words. `cover_desk` is the cover desk
/// permission, which a teacher holds only as the designated coordinator.
fn defs(req: &Request<'_>, cover_desk: bool, write: bool, no_receipts: bool, family: &Family) -> Vec<Def> {
    let actor = &req.actor;
    let teaches = actor.role == Role::Teacher;
    let mut defs: Vec<Def> = TASKS
        .iter()
        .filter(|d| d.roles.contains(&actor.role))
        .filter(|d| match d.key {
            "receipts" if no_receipts => false,
            "statement" => family.pays,
            "child-enquiry" => !family.asks_about.is_empty(),
            "pay" | "receipts" => may(actor, Action::ViewTuition),
            "enrol" => may(actor, Action::WriteStudents),
            "paper-print" | "paper-enter" => may(actor, Action::ManagePaper),
            "guardians" | "guardian-record" => may(actor, Action::SearchGuardians),
            "staff-record" => may(actor, Action::ViewStaffDirectory),
            "write-guardian" => write && may(actor, Action::ViewConversations) && may(actor, Action::SearchGuardians),
            "write-staff" => write && may(actor, Action::ViewConversations) && may(actor, Action::ViewStaffDirectory),
            "roster" => may(actor, Action::ViewGroups),
            "cancel-lesson" | "cancel-group-lesson" => teaches || may(actor, Action::ManageSessionChanges),
            "cancel-teacher-lesson" | "move-lesson" => may(actor, Action::ManageSessionChanges),
            "cover-lesson" | "teacher-absence" => cover_desk,
            k if adds(k) || retimes(k) => may(actor, Action::ManageSessionChanges),
            "group-notice" => teaches || may(actor, Action::ViewGroups),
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
async fn named_records(req: &Request<'_>, tr: Translator, words: &[String], sure: bool, wanted: Option<Kind>, cover_desk: bool) -> db::Result<Vec<Found>> {
    for word in words.iter().take(3) {
        let found = records(req, tr, Some(word), wanted, cover_desk).await?;
        // Groups are never narrowed, so they say nothing about the word.
        if found.iter().any(|f| f.kind != Kind::Group) {
            return Ok(found);
        }
    }
    if sure || wanted.is_some() { records(req, tr, None, wanted, cover_desk).await } else { Ok(Vec::new()) }
}

/// The records of every kind this role may search, narrowed by `word` when there is one.
async fn records(req: &Request<'_>, tr: Translator, word: Option<&str>, wanted: Option<Kind>, cover_desk: bool) -> db::Result<Vec<Found>> {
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
    // A tuition holder who may not search guardians finds the payers, and only their accounts (044).
    if want(Kind::Guardian) && !may(actor, Action::SearchGuardians) && may(actor, Action::ViewTuition) {
        for p in db::tuition::reads::payer_rows(&req.tx, today, q, CANDIDATES).await.map_err(|e| match e {
            db::tuition::TuitionError::Db(e) => e,
            other => db::Error::Data(other.to_string()),
        })? {
            out.push(Found {
                kind: Kind::Guardian,
                id: p.id,
                name: p.name,
                numbers: p.phone.unwrap_or_default(),
                detail: p.children,
                screen: "payer",
                path: format!("finance/tuition/payers/{}", p.id),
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
    } else if want(Kind::Staff) && cover_desk {
        // The coordinator names a colleague only as the absence form does: as the target of the desk's
        // tasks, never as a record to open (their record is the office's).
        let narrow = arabic::normalise(q);
        for (id, name) in db::spotlight::absence_staff(&req.tx).await?.into_iter().filter(|(_, n)| arabic::normalise(n).contains(&narrow)) {
            out.push(Found { kind: Kind::Staff, id, name, detail: String::new(), numbers: String::new(), screen: "staff_member", path: String::new() });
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

/// The lessons of `on` of the person (teacher) or of the school (office), and, today, which one is on
/// now.
async fn lessons(req: &Request<'_>, now: DateTime<Utc>, on: NaiveDate) -> db::Result<(Vec<SessionView>, Option<Uuid>)> {
    let actor = &req.actor;
    let today = actor.school.today;
    let mut sessions = match actor.role {
        Role::Teacher => db::timetable::reads::teacher_sessions(&req.tx, actor.person_id, on, on + Duration::days(1)).await?,
        Role::Director | Role::Administrator => db::timetable::reads::office_today(&req.tx, on).await?,
        _ => Vec::new(),
    };
    sessions.retain(|s| s.status != "cancelled" && s.date == on);
    let time = SchoolFormat::new(&actor.school, crate::page::translator_for_actor(actor)).local(now).time();
    // The lesson running now or about to start, else the latest one still waiting for its register.
    let current = (actor.role == Role::Teacher && on == today)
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

/// The words that mark a value, in the person's language. Only the tasks this person has make a
/// number an amount or recipient words count (FR-015, FR-017).
fn value_words(actor: &db::context::Actor, tr: Translator, fmt: &SchoolFormat, defs: &[Def]) -> values::Words {
    let has = |key: &str| defs.iter().any(|d| d.key == key);
    let currency = &actor.school.currency;
    let own = match tr.t(&format!("spotlight-words-currency-{currency}")) {
        s if s.starts_with("spotlight-") => String::new(),
        s => s,
    };
    // A title word another task shares («تسجيل») does not mean payment; the synonyms do.
    let payment = if has("pay") && may(actor, Action::RecordTuition) {
        let others: HashSet<String> = defs
            .iter()
            .filter(|d| d.key != "pay")
            .flat_map(|d| {
                engine::words(&format!("{} {}", tr.t(&format!("spotlight-task-{}", words_key(d.key))), tr.t(&format!("spotlight-alias-{}", words_key(d.key)))))
            })
            .collect();
        let title: Vec<String> = engine::words(&tr.t("spotlight-task-pay")).into_iter().filter(|w| !others.contains(w)).collect();
        format!("{} {}", title.join(" "), tr.t("spotlight-alias-pay"))
    } else {
        String::new()
    };
    let message = ["group-notice", "pupil-message"].into_iter().filter(|k| has(k)).map(|k| tr.t(&format!("spotlight-alias-{k}"))).collect::<Vec<_>>().join(" ");
    values::Words {
        yesterday: tr.t("spotlight-words-yesterday"),
        today: tr.t("spotlight-words-today"),
        tomorrow: tr.t("spotlight-words-tomorrow"),
        months: (1..=12).map(|m| vec![fmt.month_name(m), tr.t(&format!("month-{m}"))]).collect(),
        currency: format!("{own} {currency} {}", tr.t(&format!("currency-{currency}"))),
        other_currency: tr.t("spotlight-words-currency-other"),
        payment,
        message,
        lesson: if has("add-extra-lesson") { tr.t("spotlight-words-lesson") } else { String::new() },
        weekdays: (1..=7).map(|n| tr.t(&format!("spotlight-words-weekday-{n}"))).collect(),
        guardians: tr.t("spotlight-words-guardians"),
        students: tr.t("spotlight-words-students"),
    }
}

/// The weekday and date of a part or choice: «الاثنين 21 ديسمبر 2026».
fn day_label(tr: Translator, fmt: &SchoolFormat, d: NaiveDate) -> String {
    let day = tr.t(&format!("weekday-{}", d.weekday().number_from_monday()));
    tr.t_args("spotlight-part-date", &Args::new().str("day", day).str("date", fmt.date(d)))
}

/// An amount in major units for a target's `amount`, Western digits: 500000 minor units of 2 → «5000».
fn major(minor: i64, units: u8) -> String {
    let scale = 10_i64.pow(u32::from(units));
    match minor % scale {
        0 => (minor / scale).to_string(),
        frac => format!("{}.{}", minor / scale, format!("{frac:0width$}", width = units as usize).trim_end_matches('0')),
    }
}

/// Shapes the parts of the typed values, with the problem that stops one being used as typed
/// (FR-009, FR-013, FR-015, FR-017).
struct Parts<'a> {
    tr: Translator,
    fmt: &'a SchoolFormat,
    units: u8,
    currency: &'a str,
}

impl Parts<'_> {
    fn money(&self, minor: i64) -> String {
        amount_text(minor, self.units, self.fmt.digits, self.currency, &self.tr)
    }

    fn part(&self, kind: &'static str, label: String, problem: Option<&str>, without: &str, choices: Vec<Choice>) -> Part {
        Part { kind, label, problem: problem.map(|p| self.tr.t(&format!("spotlight-problem-{p}"))), without: without.to_string(), choices }
    }

    fn date(&self, v: &values::Value<Date>, unused: bool, past: bool) -> Part {
        let choices = |dates: Vec<NaiveDate>| dates.into_iter().zip(&v.choices).map(|(d, q)| Choice { label: day_label(self.tr, self.fmt, d), q: q.clone() }).collect();
        match &v.value {
            Date::On(d) => {
                let problem = if unused { Some("date-unused") } else { past.then_some("date-past") };
                self.part("date", day_label(self.tr, self.fmt, *d), problem, &v.without, Vec::new())
            }
            Date::Invalid => self.part("date", v.typed.clone(), Some("date-invalid"), &v.without, Vec::new()),
            Date::Year(a, b) => self.part("date", v.typed.clone(), Some("date-year"), &v.without, choices(vec![*a, *b])),
            Date::Two(dates) => self.part("date", v.typed.clone(), Some("date-two"), &v.without, choices(dates.clone())),
        }
    }

    fn time(&self, v: &values::Value<values::Time>, unused: bool) -> Part {
        let clock = |t: chrono::NaiveTime| arabic::digits::localise_digits(&t.format("%H:%M").to_string(), self.tr.digits);
        match &v.value {
            values::Time::At(t) => self.part("time", clock(*t), unused.then_some("time-unused"), &v.without, Vec::new()),
            values::Time::Invalid => self.part("time", v.typed.clone(), Some("time-invalid"), &v.without, Vec::new()),
            values::Time::Two(times) => {
                let choices = times.iter().zip(&v.choices).map(|(t, q)| Choice { label: clock(*t), q: q.clone() }).collect();
                self.part("time", v.typed.clone(), Some("time-two"), &v.without, choices)
            }
        }
    }

    fn amount(&self, v: &values::Value<Amount>, unused: bool, record: Option<Vec<Choice>>) -> Part {
        let choices = |amounts: Vec<i64>| amounts.into_iter().zip(&v.choices).map(|(a, q)| Choice { label: self.money(a), q: q.clone() }).collect();
        let (label, problem, choices) = match &v.value {
            Amount::Minor(a) => match record {
                Some(choices) => (v.typed.clone(), Some("amount-record"), choices),
                None => (self.money(*a), unused.then_some("amount-unused"), Vec::new()),
            },
            Amount::Zero => (v.typed.clone(), Some("amount-zero"), Vec::new()),
            Amount::Negative => (v.typed.clone(), Some("amount-negative"), Vec::new()),
            Amount::Precision => (v.typed.clone(), Some("amount-precision"), Vec::new()),
            Amount::Range => (v.typed.clone(), Some("amount-range"), Vec::new()),
            Amount::Currency => (v.typed.clone(), Some("amount-currency"), Vec::new()),
            Amount::Separator(g, d) => (v.typed.clone(), Some("amount-separator"), choices(vec![*g, *d])),
            Amount::Two(amounts) => (v.typed.clone(), Some("amount-two"), choices(amounts.clone())),
        };
        self.part("amount", label, problem, &v.without, choices)
    }
}

/// The next school midnight after `today`, when a relative date changes meaning (FR-013).
fn midnight(fmt: &SchoolFormat, today: NaiveDate) -> Option<DateTime<Utc>> {
    let next = (today + Duration::days(1)).and_hms_opt(0, 0, 0)?;
    fmt.zone.from_local_datetime(&next).earliest().map(|t| t.with_timezone(&Utc))
}

pub async fn run(req: &Request<'_>, params: &Params, now: DateTime<Utc>) -> db::Result<Answer> {
    let actor = &req.actor;
    let tr = crate::page::translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = actor.school.today;
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let q = params.q.trim();
    let free = params.record.is_none() && params.task.is_none();

    // The cover desk is a relationship for a teacher (the coordinator): checked only once something
    // is asked, since the idle shortcuts never include its tasks.
    let cover_desk = (!q.is_empty() || !free)
        && matches!(actor.role, Role::Director | Role::Administrator | Role::Teacher)
        && crate::web::attendance_ui::allow_action(req, Action::CoverDesk, &Resource::School(actor.school_id), today).await;
    let family = Family::load(req).await?;
    let defs = defs(req, cover_desk, params.write, params.no_receipts, &family);
    let pages = pages(actor, params.places);
    let text = |d: &Def| Task {
        title: tr.t(&format!("spotlight-task-{}", words_key(d.key))),
        aliases: tr.t(&format!("spotlight-alias-{}", words_key(d.key))),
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

    // Stage 2: the typed values, in the free field or kept by the chooser of a task (FR-009); browsing
    // a record reads none.
    let units = u8::try_from(actor.school.currency_minor_units).unwrap_or(2);
    let words = value_words(actor, tr, &fmt, &defs);
    let mut read = match params.values.as_deref() {
        _ if free => values::read(q, today, units, &words),
        Some(kept) if params.task.is_some() => Read { rest: q.to_string(), ..values::read(kept, today, units, &words) },
        _ => Read { rest: q.to_string(), ..Read::default() },
    };
    let rest = read.rest.clone();
    let mut typed_date = match read.date.as_ref().map(|v| &v.value) {
        Some(Date::On(d)) => Some(*d),
        _ => None,
    };
    let on = typed_date.unwrap_or(today);

    // Which records to read: one record, the targets of one task, the names typed, or the current lesson.
    let chosen = params.record.as_deref().and_then(|r| r.split_once(':')).and_then(|(k, id)| Some((kind_of(k)?, Uuid::parse_str(id).ok()?)));
    let picker = params.task.as_deref().and_then(|key| defs.iter().position(|d| d.key == key));
    let (words_of_names, sure) = name_words(&rest, &tasks);
    let typed_name = rest.chars().count() >= MIN_CHARS && !words_of_names.is_empty();
    let (sessions, current_lesson) = lessons(req, now, on).await?;
    let current_group = sessions.iter().find(|s| Some(s.id) == current_lesson).map(|s| s.group_id);

    let mut found = if let Some((kind, id)) = chosen {
        records(req, tr, None, Some(kind), cover_desk).await?.into_iter().filter(|f| f.id == id).collect()
    } else if let Some(i) = picker {
        named_records(req, tr, &words_of_names, sure, defs[i].target, cover_desk).await?
    } else if typed_name {
        named_records(req, tr, &words_of_names, sure, None, cover_desk).await?
    } else if params.student.is_some() {
        records(req, tr, None, None, cover_desk).await?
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
    let classes = db::spotlight::classes(&req.tx, &students, on).await?;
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

    // Lessons are targets of tasks; they are not listed by their own name. Nor is a colleague the
    // coordinator may only name on the absence form.
    let listed = |r: &engine::Ranked| {
        r.task.is_some()
            || r.record.is_some_and(|i| match found[i].kind {
                Kind::Session => false,
                Kind::Staff => may(actor, Action::ViewStaffDirectory),
                _ => true,
            })
    };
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
                engine::rank(&rest, &input).into_iter().filter(|r| r.task.is_none()).collect()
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
            let mut list = engine::rank(&rest, &input);
            list.retain(listed);
            list
        }
    };
    let task_key = |r: &engine::Ranked| r.task.and_then(|j| defs.get(j)).map(|d| d.key);
    // 054 FR-014: no «مراسلة» row for oneself or for a person who has not joined.
    let writes = |r: &engine::Ranked| task_key(r).filter(|k| k.starts_with("write-"));
    if ranked.iter().any(|r| writes(r).is_some()) {
        let writer = crate::web::conversations::Writer::load(req).await?;
        ranked.retain(|r| match (writes(r), r.record.and_then(|i| found.get(i))) {
            (Some(key), Some(f)) => writer.allows(f.id, key == "write-guardian"),
            _ => true,
        });
    }
    ranked.retain(|r| task_key(r) != Some("child-enquiry") || r.record.is_none_or(|i| family.asks_about.contains(&found[i].id)));
    let listed_tasks: HashSet<&str> = ranked.iter().filter_map(&task_key).collect();
    ranked.retain(|r| {
        let page = r.task.and_then(|j| j.checked_sub(defs.len())).and_then(|j| page_task(&pages[j].id));
        page.is_none_or(|task| !listed_tasks.contains(task))
    });
    if free {
        // A notice to groups is offered once a message word is typed: a group's name alone does not
        // ask «to whom?» (FR-017).
        ranked.retain(|r| task_key(r) != Some("group-notice") || read.message.is_some());
    }

    // Alone, a lesson task has its own row; on a group or a teacher it is offered once one is found.
    ranked.retain(|r| task_key(r).is_none_or(|k| words_key(k) == k || !(adds(k) || retimes(k)) || r.record.is_some()));
    // The values narrow the rows to the tasks that take each of them (FR-009).
    let has = (read.date.is_some(), read.amount.is_some(), read.recipients.is_some(), read.time.is_some());
    let mut unused = (false, false, false, false);
    // The chooser's rows are its task's, which took the values when it was offered.
    if free && (has.0 || has.1 || has.2 || has.3) {
        let fits = |r: &engine::Ranked| task_key(r).is_some_and(|k| (!has.0 || dated(k)) && (!has.1 || k == "pay") && (!has.2 || addressed(k)) && (!has.3 || adds(k)));
        let kept: Vec<engine::Ranked> = ranked.iter().filter(|r| fits(r)).cloned().collect();
        if !kept.is_empty() && !rest.is_empty() {
            ranked = kept;
        } else {
            // The words may be a task's own («غيابات اليوم», «اليوم» alone): then nothing typed was a
            // value, and the answer is stage 1's.
            let mut whole = engine::rank(q, &input);
            whole.retain(listed);
            whole.retain(|r| task_key(r) != Some("group-notice"));
            if !whole.is_empty() {
                ranked = whole;
                read = Read { rest: q.to_string(), ..Read::default() };
                typed_date = None;
            } else {
                // Names and tasks matched, but none takes the value: say which value (FR-009).
                if !rest.is_empty() && !ranked.is_empty() {
                    let takes = |f: fn(&str) -> bool| ranked.iter().any(|r| task_key(r).is_some_and(f));
                    unused = (has.0 && !takes(dated), has.1 && !takes(|k| k == "pay"), has.2 && !takes(addressed), has.3 && !takes(adds));
                    if unused == (false, false, false, false) {
                        unused = has;
                    }
                }
                ranked.clear();
            }
        }
    }
    // A lesson that has passed is not changed (FR-013): its rows go, or the date is the problem.
    let changes = |r: &engine::Ranked| task_key(r).is_some_and(|k| cancels(k) || k == "move-lesson");
    let past = typed_date.is_some_and(|d| d < today) && !ranked.is_empty() && ranked.iter().all(changes);
    if typed_date.is_some_and(|d| d < today) {
        ranked.retain(|r| !changes(r));
    }

    // The parts. Recipients are asked for when a notice to groups is typed without them (FR-017). The
    // chooser shows none: they were shown, and settled, before its task was offered.
    let mut parts = Vec::new();
    let shaper = Parts { tr, fmt: &fmt, units, currency: &actor.school.currency };
    if let Some(v) = read.date.as_ref().filter(|_| free) {
        parts.push(shaper.date(v, unused.0, past));
    }
    if let Some(v) = read.time.as_ref().filter(|_| free) {
        parts.push(shaper.time(v, unused.3));
    }
    if let Some(v) = read.amount.as_ref().filter(|_| free) {
        // A number that is also the school number of a pupil found may be either (FR-015, edge case).
        let record = match v.value {
            Amount::Minor(minor) if found.iter().any(|f| f.kind == Kind::Student && !f.numbers.is_empty() && arabic::normalise(&f.numbers) == arabic::normalise(&v.typed)) => {
                let currency_word = words.currency.split_whitespace().next().unwrap_or(&actor.school.currency);
                let at = v.tokens.first().copied().unwrap_or_default();
                Some(vec![
                    Choice { label: tr.t_args("spotlight-choice-record", &Args::new().str("value", v.typed.clone())), q: v.without.clone() },
                    Choice { label: shaper.money(minor), q: values::insert_after(q, at, currency_word) },
                ])
            }
            _ => None,
        };
        parts.push(shaper.amount(v, unused.1, record));
    }
    if let Some(v) = read.recipients.as_ref().filter(|_| free) {
        let label = tr.t(&format!("spotlight-part-recipients-{}", v.value.as_str()));
        parts.push(shaper.part("recipients", label, unused.2.then_some("recipients-unused"), &v.without, Vec::new()));
    } else if let Some(message) = read.message
        && free
        && ranked.iter().any(|r| task_key(r) == Some("group-notice"))
    {
        let choices = [GroupRecipients::Guardians, GroupRecipients::Students, GroupRecipients::Both]
            .into_iter()
            .map(|r| Choice { label: tr.t(&format!("spotlight-recipients-{}", r.as_str())), q: values::with_recipients(q, message, r, &words) })
            .collect();
        parts.push(shaper.part("recipients", tr.t("spotlight-part-recipients-missing"), Some("recipients-missing"), q, choices));
    }
    let valid_until = read.date.as_ref().filter(|v| v.value != Date::Invalid).and_then(|_| midnight(&fmt, today));
    if parts.iter().any(|p| p.problem.is_some()) {
        ranked.clear();
    }

    let suggestion = if ranked.is_empty() && !q.is_empty() && chosen.is_none() && picker.is_none() && parts.is_empty() {
        engine::suggestion(q, &input)
    } else {
        None
    };

    // Before typing, the office starts with the two timetable actions, after a register waiting (064 FR-041).
    if free && q.is_empty() {
        ranked.sort_by_key(|r| match task_key(r) {
            Some("register") if r.record.is_some() => 0,
            Some("add-extra-lesson") => 1,
            Some("change-timetable") => 2,
            // The office's order is otherwise unchanged.
            _ if matches!(actor.role, Role::Director | Role::Administrator) => 3,
            _ => 0,
        });
    }

    let before = ranked.len();
    if !params.all && q.is_empty() && chosen.is_none() && picker.is_none() && parts.is_empty() {
        // Before typing: the role's shortcuts only.
        ranked.truncate(IDLE);
    } else if !params.all && chosen.is_none() && picker.is_none() && parts.is_empty() {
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
    } else if picker.is_some() && !params.all {
        ranked.truncate(8);
    }
    let hidden = before - ranked.len();

    // What the rows shown need: who pays, the cover desk of the day, the programme of each lesson.
    let row_students = |key: &str| -> Vec<Uuid> { ranked.iter().filter(|r| task_key(r) == Some(key)).filter_map(|r| r.record.map(|i| found[i].id)).collect() };
    let paying: Vec<Uuid> = ranked.iter().filter(|r| r.task.is_some_and(|j| defs.get(j).is_some_and(|d| d.screen == "payer"))).filter_map(|r| r.record.map(|i| found[i].id)).collect();
    let payers = db::spotlight::payers(&req.tx, &paying, today).await?;
    let desk = if ranked.iter().any(|r| task_key(r) == Some("cover-lesson")) { db::cover::desk(&req.tx, on).await? } else { Vec::new() };
    let dated_pupils: HashSet<Uuid> = if typed_date.is_some() { row_students("attendance").into_iter().collect() } else { HashSet::new() };
    // The lessons a group or a teacher has on the typed date, else over the next two weeks, for the first
    // records found: one read each (038 FR-052).
    let mut upcoming: HashMap<Uuid, Vec<SessionView>> = HashMap::new();
    for r in ranked.iter().filter(|r| matches!(task_key(r), Some("cancel-group-lesson" | "cancel-teacher-lesson"))) {
        let Some(f) = r.record.map(|i| &found[i]) else {
            continue;
        };
        if upcoming.len() == CANCEL_RECORDS {
            break;
        }
        let (from, to) = typed_date.map_or((today, today + Duration::days(14)), |d| (d, d + Duration::days(1)));
        let mut list = if actor.role == Role::Teacher {
            db::timetable::reads::teacher_sessions(&req.tx, actor.person_id, from, to).await?
        } else {
            let filter = match f.kind {
                Kind::Group => db::timetable::reads::Filter { group_id: Some(f.id), ..Default::default() },
                _ => db::timetable::reads::Filter { teacher_id: Some(f.id), ..Default::default() },
            };
            db::timetable::reads::office_sessions(&req.tx, from, to, &filter).await?
        };
        list.retain(|s| s.editable && s.status != "cancelled" && (f.kind != Kind::Group || s.group_id == f.id));
        list.truncate(CANCEL_LESSONS);
        upcoming.insert(f.id, list);
    }
    let lesson_groups: Vec<Uuid> = {
        let mut ids: Vec<Uuid> = sessions.iter().chain(upcoming.values().flatten()).map(|s| s.group_id).chain(desk.iter().map(|a| a.group_id)).collect();
        ids.sort();
        ids.dedup();
        let wanted = !dated_pupils.is_empty() || !desk.is_empty() || ranked.iter().any(changes);
        if wanted { ids } else { Vec::new() }
    };
    let programmes = db::spotlight::programmes(&req.tx, &lesson_groups).await?;
    let register_of = if dated_pupils.is_empty() { HashMap::new() } else { db::spotlight::registers(&req.tx, &sessions.iter().map(|s| s.id).collect::<Vec<_>>(), on).await? };
    let time = |t: chrono::NaiveTime| arabic::digits::localise_digits(&t.format("%H:%M").to_string(), tr.digits);
    let lesson = |group: Uuid, label: &str, start: chrono::NaiveTime| {
        [label.to_string(), programmes.get(&group).cloned().unwrap_or_default(), time(start)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    };
    let date_query = || typed_date.map(|d| ("date", d.to_string()));
    let typed_time = match read.time.as_ref().map(|v| &v.value) {
        Some(values::Time::At(t)) => Some(*t),
        _ => None,
    };
    let ctx = Ctx { root: &root, role: actor.role, date: typed_date, time: typed_time, recipients: read.recipients.as_ref().map(|v| v.value), payers: &payers };
    // What a task row that needs a target hands its chooser: the values as read, the date written out so
    // that it keeps its day across midnight (FR-013).
    let kept = (free && (read.date.is_some() || read.time.is_some() || read.amount.is_some() || read.recipients.is_some())).then(|| match (&read.date, typed_date) {
        (Some(v), Some(d)) => format!("{} {d}", v.without),
        _ => q.to_string(),
    });

    let mut rows: Vec<Row> = Vec::new();
    let mut notices_done = false;
    for r in &ranked {
        let added = rows.len();
        let record = r.record.map(|i| &found[i]);
        let detail = record.map(|f| {
            let groups = classes.get(&f.id).map(|c| c.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("، ")).unwrap_or_default();
            [tr.t(&format!("spotlight-kind-{}", kind_word(f.kind))), groups, f.detail.clone()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        });
        let subtitle = |f: &Found| format!("{} · {}", f.name, detail.clone().unwrap_or_default());
        match r.task {
            None => {
                let f = record.expect("a row without a task is a record");
                let key = format!("{}:{}", kind_word(f.kind), f.id);
                let browsable = defs.iter().any(|d| d.target == Some(f.kind));
                rows.push(Row {
                    id: key.clone(),
                    kind_of_row: "record",
                    record_kind: Some(kind_word(f.kind)),
                    title: f.name.clone(),
                    subtitle: detail,
                    icon: kind_icon(f.kind),
                    best: false,
                    record: browsable.then_some(key),
                    needs: None,
                    task: None,
                    tier: Tier::Idle,
                    subject: None,
                    membership_id: None,
                    role_label: None,
                    child: None,
                    target: Some(Target { screen: f.screen, id: Some(f.id), query: Vec::new(), web_path: format!("{root}/{}", f.path) }),
                });
            }
            Some(j) if j >= defs.len() => {
                let p = &pages[j - defs.len()];
                rows.push(Row {
                    id: format!("page:{}", p.id),
                    kind_of_row: "page",
                    record_kind: None,
                    title: input.tasks[j].title.clone(),
                    subtitle: Some(tr.t("spotlight-page")),
                    icon: p.icon,
                    best: false,
                    record: None,
                    needs: None,
                    task: None,
                    tier: Tier::Idle,
                    subject: None,
                    membership_id: None,
                    role_label: None,
                    child: None,
                    target: Some(Target { screen: "page", id: None, query: vec![("page", p.id.clone())], web_path: p.href.clone() }),
                });
            }
            Some(j) => {
                let d = &defs[j];
                let task_row = |id: String, kind: Option<&'static str>, title: String, subtitle: Option<String>, icon: &'static str, task: &'static str, target: Target| Row {
                    id,
                    kind_of_row: "task",
                    record_kind: kind,
                    title,
                    subtitle,
                    icon,
                    best: false,
                    record: None,
                    needs: None,
                    task: Some(task.to_string()),
                    target: Some(target),
                    tier: Tier::Idle,
                    subject: None,
                    membership_id: None,
                    role_label: None,
                    child: None,
                };
                match (d.key, record) {
                    // A pupil's attendance on a typed date: one row per eligible lesson of theirs that day
                    // (FR-014). The register opens with the pupil highlighted and «absent» suggested; it
                    // records nothing until the person taps the mark.
                    ("attendance", Some(f)) if typed_date.is_some() => {
                        let groups: Vec<Uuid> = classes.get(&f.id).map(|c| c.iter().map(|(g, _)| *g).collect()).unwrap_or_default();
                        // A lesson of a later day is not eligible: its register refuses to open (004).
                        for s in sessions.iter().filter(|s| groups.contains(&s.group_id) && s.date <= today) {
                            // In daily mode a group's lessons share the register its first lesson keeps;
                            // the others have no register page: the day is offered once (FR-014).
                            let Some(&register) = register_of.get(&s.id) else {
                                continue;
                            };
                            let status = &sessions.iter().find(|x| x.id == register).unwrap_or(s).status;
                            let state = tr.t(if status == "taught" { "spotlight-lesson-submitted" } else { "spotlight-lesson-open" });
                            rows.push(task_row(
                                format!("task:register:{register}:{}", f.id),
                                Some("session"),
                                tr.t("spotlight-task-register"),
                                Some(format!("{} · {} · {state}", f.name, lesson(s.group_id, &s.group_label, s.start))),
                                "clipboard-check",
                                "register",
                                Target {
                                    screen: "register",
                                    id: Some(register),
                                    query: [date_query(), Some(("student", f.id.to_string())), Some(("mark", "absent".to_string()))].into_iter().flatten().collect(),
                                    web_path: format!("{root}/sessions/{register}/register?student={}&mark=absent", f.id),
                                },
                            ));
                        }
                    }
                    ("cancel-group-lesson" | "cancel-teacher-lesson", record) => {
                        // Without a group or a teacher, «إلغاء حصة» itself asks for the lesson.
                        let Some(f) = record else { continue };
                        for s in upcoming.get(&f.id).into_iter().flatten() {
                            rows.push(task_row(
                                format!("task:cancel-lesson:{}", s.id),
                                Some("session"),
                                input.tasks[j].title.clone(),
                                Some(format!("{} · {}", lesson(s.group_id, &s.group_label, s.start), day_label(tr, &fmt, s.date))),
                                d.icon,
                                "cancel-lesson",
                                Target {
                                    screen: "session_cancellation",
                                    id: Some(s.id),
                                    query: vec![("date", s.date.to_string())],
                                    web_path: format!("{root}/sessions/{}/cancel", s.id),
                                },
                            ));
                        }
                    }
                    ("cancel-lesson" | "move-lesson", Some(f)) => {
                        let s = sessions.iter().find(|s| s.id == f.id);
                        // A lesson marked, locked or gone cannot be cancelled: it is not offered.
                        if d.key == "cancel-lesson" && s.is_some_and(|s| !s.editable) {
                            continue;
                        }
                        rows.push(task_row(
                            format!("task:{}:{}", d.key, f.id),
                            Some("session"),
                            input.tasks[j].title.clone(),
                            Some(s.map_or_else(|| f.name.clone(), |s| lesson(s.group_id, &s.group_label, s.start))),
                            d.icon,
                            d.key,
                            target_of(d, Some(f), &ctx),
                        ));
                    }
                    // Cover: only the lessons the desk lists for this teacher's reported absence, then
                    // reporting an absence (FR-005).
                    ("cover-lesson", Some(f)) => {
                        for a in desk.iter().filter(|a| a.absent_staff_id == f.id) {
                            rows.push(task_row(
                                format!("task:cover-lesson:{}", a.session_id),
                                Some("session"),
                                input.tasks[j].title.clone(),
                                Some(format!("{} · {}", lesson(a.group_id, &a.group_label, a.start_time), a.absent_staff_name)),
                                d.icon,
                                "cover-lesson",
                                Target {
                                    screen: "cover_options",
                                    id: Some(a.session_id),
                                    // The desk's day, typed or not: the apps open the options of that day's desk.
                                    query: vec![("date", on.to_string()), ("absence", a.absence_id.to_string())],
                                    web_path: format!("{root}/cover/sessions/{}", a.session_id),
                                },
                            ));
                        }
                        if let Some(absence) = defs.iter().find(|d| d.key == "teacher-absence") {
                            rows.push(task_row(
                                format!("task:teacher-absence:{}", f.id),
                                Some("staff"),
                                tr.t("spotlight-task-teacher-absence"),
                                Some(subtitle(f)),
                                absence.icon,
                                "teacher-absence",
                                target_of(absence, Some(f), &ctx),
                            ));
                        }
                    }
                    // A payment with an amount: one row per payer, never one picked for the person (FR-016).
                    ("pay", Some(f)) if matches!(read.amount.as_ref().map(|v| &v.value), Some(Amount::Minor(_))) => {
                        let Some(Amount::Minor(minor)) = read.amount.as_ref().map(|v| v.value.clone()) else {
                            continue;
                        };
                        let amount = major(minor, units);
                        match payers.get(&f.id).map(Vec::as_slice) {
                            Some(list) if !list.is_empty() => {
                                for (payer, name) in list {
                                    let paid_by = [f.name.clone(), format!("{}: {name}", tr.t("guardians-flag-payer"))].join(" · ");
                                    rows.push(task_row(
                                        format!("task:pay:{}:{payer}", f.id),
                                        Some("student"),
                                        input.tasks[j].title.clone(),
                                        Some(paid_by),
                                        d.icon,
                                        "pay",
                                        Target {
                                            screen: "payment_new",
                                            id: Some(*payer),
                                            query: vec![("amount", amount.clone()), ("student", f.id.to_string())],
                                            web_path: format!("{root}/finance/tuition/payers/{payer}/payments/new?amount={amount}"),
                                        },
                                    ));
                                }
                            }
                            // No payer: the list, where one is chosen or added.
                            _ => rows.push(task_row(format!("task:pay:{}", f.id), Some("student"), input.tasks[j].title.clone(), Some(subtitle(f)), d.icon, "pay", target_of(d, Some(f), &ctx))),
                        }
                    }
                    // A message about a pupil: an announcement to their guardians, or the guardians' tab for a
                    // private call or conversation (FR-017). Never a discussion room.
                    ("pupil-message", Some(f)) => {
                        let recipients = read.recipients.as_ref().map_or(GroupRecipients::Guardians, |v| v.value);
                        rows.push(task_row(
                            format!("task:pupil-message:{}", f.id),
                            Some("student"),
                            tr.t("spotlight-message-announcement"),
                            Some(subtitle(f)),
                            d.icon,
                            "pupil-message",
                            Target {
                                screen: "compose",
                                id: None,
                                query: vec![("student", f.id.to_string()), ("recipients", recipients.as_str().to_string())],
                                web_path: format!("{root}/inbox/compose?student={}&recipients={}", f.id, recipients.as_str()),
                            },
                        ));
                        if let Some(private) = defs.iter().find(|d| d.key == "guardians") {
                            rows.push(task_row(format!("task:guardians:{}", f.id), Some("student"), tr.t("spotlight-message-private"), Some(subtitle(f)), private.icon, "guardians", target_of(private, Some(f), &ctx)));
                        }
                    }
                    // A notice to the groups typed: all of them first when there are several, then each,
                    // by name (FR-017). Nothing is saved until the composer saves.
                    ("group-notice", Some(_)) if free => {
                        if std::mem::replace(&mut notices_done, true) {
                            continue;
                        }
                        let groups: Vec<&Found> = ranked.iter().filter(|r| task_key(r) == Some("group-notice")).filter_map(|r| r.record.map(|i| &found[i])).collect();
                        let recipients = read.recipients.as_ref().map(|v| v.value.as_str());
                        let compose = |ids: &[Uuid]| {
                            let ids = ids.iter().map(Uuid::to_string).collect::<Vec<_>>().join(",");
                            let mut query = vec![("groups", ids.clone())];
                            let mut path = format!("{root}/inbox/compose?groups={ids}");
                            if let Some(r) = recipients {
                                query.push(("recipients", r.to_string()));
                                path.push_str(&format!("&recipients={r}"));
                            }
                            Target { screen: "compose", id: None, query, web_path: path }
                        };
                        if groups.len() > 1 {
                            let ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
                            rows.push(task_row(
                                format!("task:group-notice:{}", ids.iter().map(Uuid::to_string).collect::<Vec<_>>().join(",")),
                                Some("group"),
                                tr.t("spotlight-groups-all"),
                                Some(groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join("، ")),
                                d.icon,
                                "group-notice",
                                compose(&ids),
                            ));
                        }
                        for g in groups {
                            rows.push(task_row(format!("task:group-notice:{}", g.id), Some("group"), input.tasks[j].title.clone(), Some(g.name.clone()), d.icon, "group-notice", compose(&[g.id])));
                        }
                    }
                    _ => {
                        let target = match (d.target, record) {
                            (Some(_), None) => None,
                            (_, record) => Some(target_of(d, record, &ctx)),
                        };
                        rows.push(Row {
                            id: record.map_or_else(|| format!("task:{}", words_key(d.key)), |f| format!("task:{}:{}", words_key(d.key), f.id)),
                            kind_of_row: "task",
                            record_kind: record.map(|f| kind_word(f.kind)),
                            title: input.tasks[j].title.clone(),
                            subtitle: record.map(subtitle).or_else(|| d.target.map(|k| tr.t(&format!("spotlight-choose-{}", kind_word(k))))),
                            icon: d.icon,
                            best: false,
                            record: None,
                            needs: target.is_none().then(|| d.target.map(kind_word)).flatten(),
                            task: Some(match (&target, &kept) {
                                (None, Some(kept)) => format!("{}:{kept}", d.key),
                                _ if adds(d.key) || retimes(d.key) => words_key(d.key).to_string(),
                                _ => d.key.to_string(),
                            }),
                            target,
                            tier: Tier::Idle,
                            subject: None,
                            membership_id: None,
                            role_label: None,
                            child: None,
                        });
                    }
                }
            }
        }
        let subject = record.map(|f| format!("{}:{}", kind_word(f.kind), f.id));
        for row in &mut rows[added..] {
            row.tier = r.tier;
            row.subject = subject.clone();
            row.child = record.filter(|f| actor.role == Role::Guardian && f.kind == Kind::Student).map(|f| f.name.clone());
        }
    }
    // An expansion may meet a row listed on its own (the guardians' tab, an absence): once.
    let mut seen = HashSet::new();
    rows.retain(|r| seen.insert(r.id.clone()));
    if let Some(first) = rows.first_mut() {
        first.best = !q.is_empty() && chosen.is_none() && picker.is_none();
    }
    let total = rows.len() + hidden;
    Ok(Answer { rows, total, suggestion, parts, valid_until })
}

/// The answer under one other membership, or `None` when it is not usable (ended, idle too long).
async fn run_as(client: &mut Client, token_hash: &[u8], membership: Uuid, request_id: Uuid, params: &Params, now: DateTime<Utc>) -> db::Result<Option<(Answer, Role, Translator)>> {
    let Some(req) = db::context::begin_request(client, token_hash, membership, request_id).await? else {
        return Ok(None);
    };
    let answer = run(&req, params, now).await?;
    let (role, tr) = (req.actor.role, crate::page::translator_for_actor(&req.actor));
    req.commit().await?;
    Ok(Some((answer, role, tr)))
}

/// Says which role a row of `answer` belongs to, and for a family row, which child.
fn label(answer: &mut Answer, membership: Uuid, role: Role, tr: Translator) {
    let name = tr.t(&format!("role-{}", role.as_str().replace('_', "-")));
    for row in &mut answer.rows {
        row.membership_id = Some(membership);
        row.role_label = Some(match &row.child {
            Some(child) => format!("{name} · {child}"),
            None => name.clone(),
        });
    }
}

/// The memberships of the signed-in account in `school`, without `active` (FR-023). The school comes
/// from the request's own context, never from the client.
async fn other_roles(req: &Request<'_>, token_hash: &[u8]) -> db::Result<Vec<Uuid>> {
    let memberships = db::context::my_memberships(&req.tx, token_hash).await?;
    Ok(memberships.iter().filter(|m| m.school_id == Some(req.actor.school_id)).filter_map(|m| m.membership_id).filter(|id| *id != req.actor.membership_id).collect())
}

/// [`run`], under every role the client asked for (FR-023): each membership of this school in its own
/// transaction and context, so that no role's grant widens another's, then one merged list. `None` when
/// `as` names a membership that is not the person's own in this school. Commits `req`.
pub async fn run_roles(client_req: Request<'_>, token_hash: &[u8], params: &Params, now: DateTime<Utc>) -> db::Result<Pending> {
    let others = if params.all_roles || params.acting.is_some() { other_roles(&client_req, token_hash).await? } else { Vec::new() };
    let acting = match params.acting.as_deref() {
        None => None,
        Some(id) => match Uuid::parse_str(id) {
            Ok(id) if id == client_req.actor.membership_id => None,
            Ok(id) if others.contains(&id) => Some(id),
            _ => {
                client_req.commit().await?;
                return Ok(Pending::unknown());
            }
        },
    };
    let single = params.acting.is_some() || !params.all_roles || others.is_empty();
    let own = if acting.is_none() { Some(run(&client_req, params, now).await?) } else { None };
    let request_id = client_req.request_id;
    client_req.commit().await?;
    Ok(Pending { own, acting, others: if single { Vec::new() } else { others }, request_id, known: true })
}

/// What is left to read once the request's own transaction has ended.
pub struct Pending {
    own: Option<Answer>,
    acting: Option<Uuid>,
    others: Vec<Uuid>,
    request_id: Uuid,
    known: bool,
}

impl Pending {
    fn unknown() -> Pending {
        Pending { own: None, acting: None, others: Vec::new(), request_id: Uuid::nil(), known: false }
    }

    /// The other roles' answers on the same connection, merged into the active one's.
    pub async fn finish(self, client: &mut Client, token_hash: &[u8], params: &Params, now: DateTime<Utc>) -> db::Result<Option<Answer>> {
        if !self.known {
            return Ok(None);
        }
        if let Some(id) = self.acting {
            let Some((mut answer, role, tr)) = run_as(client, token_hash, id, self.request_id, params, now).await? else {
                return Ok(None);
            };
            label(&mut answer, id, role, tr);
            return Ok(Some(answer));
        }
        let mut answers: Vec<Answer> = self.own.into_iter().collect();
        for id in self.others {
            if let Some((mut answer, role, tr)) = run_as(client, token_hash, id, self.request_id, params, now).await? {
                label(&mut answer, id, role, tr);
                answers.push(answer);
            }
        }
        Ok(Some(merge(answers, params)))
    }
}

/// One answer from several, the active role's first (FR-023); FR-011's limits apply to the whole.
fn merge(mut answers: Vec<Answer>, params: &Params) -> Answer {
    if answers.len() == 1 {
        return answers.pop().expect("one");
    }
    // The parts shown are those of the first role that found something, else of the first that read a value.
    let primary = answers.iter().position(|a| !a.rows.is_empty()).or_else(|| answers.iter().position(|a| !a.parts.is_empty())).unwrap_or(0);
    let order = {
        let keys: Vec<Vec<(Tier, Option<&str>)>> = answers.iter().map(|a| a.rows.iter().map(|r| (r.tier, (r.kind_of_row == "page").then_some(r.id.as_str()))).collect()).collect();
        engine::merge(&keys)
    };
    let collapsed: usize = answers.iter().map(|a| a.total - a.rows.len()).sum();
    let mut total = order.len() + collapsed;
    let valid_until = answers.iter().find_map(|a| a.valid_until);
    let parts = std::mem::take(&mut answers[primary].parts);
    let suggestion = if order.is_empty() { answers.iter_mut().find_map(|a| a.suggestion.take()) } else { None };
    let mut pools: Vec<Vec<Option<Row>>> = answers.into_iter().map(|a| a.rows.into_iter().map(Some).collect()).collect();
    let mut rows: Vec<Row> = order.into_iter().filter_map(|(role, row)| pools[role][row].take()).collect();
    if params.q.is_empty() && !params.all {
        // Before typing: each role already gave its own shortcuts, merged to one list of the same length.
        rows.truncate(IDLE);
    } else if !params.all && params.task.is_none() && params.record.is_none() && parts.is_empty() {
        let (mut records, mut actions, mut pages) = SHOWN;
        rows.retain(|r| {
            let left = match r.kind_of_row {
                "record" => &mut records,
                "page" => &mut pages,
                _ => &mut actions,
            };
            let keep = *left > 0;
            *left = left.saturating_sub(1);
            keep
        });
    }
    total = total.max(rows.len());
    let best = !params.q.is_empty() && params.task.is_none() && params.record.is_none();
    for (i, row) in rows.iter_mut().enumerate() {
        row.best = best && i == 0;
    }
    Answer { rows, total, suggestion, parts, valid_until }
}

/// What a target needs beyond its task and record.
struct Ctx<'a> {
    root: &'a str,
    role: Role,
    /// The typed date, which the dated tasks carry (FR-013).
    date: Option<NaiveDate>,
    /// The typed time, which a new lesson starts at (064 FR-043).
    time: Option<chrono::NaiveTime>,
    /// The typed recipients, which a notice to a group carries (FR-017).
    recipients: Option<GroupRecipients>,
    payers: &'a HashMap<Uuid, Vec<(Uuid, String)>>,
}

fn target_of(d: &Def, record: Option<&Found>, ctx: &Ctx<'_>) -> Target {
    let root = ctx.root;
    let id = record.map(|f| f.id);
    let date = ctx.date.filter(|_| dated(d.key)).map(|d| d.to_string());
    if d.screen == "payer"
        && let Some(student) = id
    {
        // One payer: straight to their account. Several or none: the person chooses (FR-016).
        return match ctx.payers.get(&student).map(Vec::as_slice) {
            Some([(payer, _)]) => Target { screen: "payer", id: Some(*payer), query: Vec::new(), web_path: format!("{root}/finance/tuition/payers/{payer}") },
            _ => Target { screen: "payers", id: None, query: vec![("studentId", student.to_string())], web_path: format!("{root}/finance/tuition/payers") },
        };
    }
    let path = id.map_or_else(|| d.path.to_string(), |id| d.path.replace("{id}", &id.to_string()));
    let mut target = Target { screen: d.screen, id, query: Vec::new(), web_path: format!("{root}/{path}") };
    match (d.key, id) {
        // The new lesson window, or the week, on the group or teacher named (064 FR-043).
        (key, _) if adds(key) || retimes(key) => {
            let subject = d.target.zip(id).map(|(kind, id)| (if kind == Kind::Group { "group" } else { "teacher" }, id.to_string()));
            let mut web = Vec::new();
            if adds(key) {
                target.query = [subject.clone(), date.clone().map(|d| ("date", d)), ctx.time.map(|t| ("start", t.format("%H:%M").to_string())), Some(("once", "1".to_string()))].into_iter().flatten().collect();
                web.extend(target.query.iter().map(|(k, v)| format!("{k}={v}")));
            } else {
                target.query = [subject.clone(), date.clone().map(|d| ("date", d))].into_iter().flatten().collect();
                web.extend(subject.map(|(kind, id)| format!("subject={kind}&id={id}")));
                web.extend(date.map(|d| format!("week={d}")));
            }
            // The id travels in the query, so that no client opens the group's or the teacher's record.
            target.id = None;
            target.web_path = format!("{root}/{}", d.path);
            if !web.is_empty() {
                target.web_path = format!("{}?{}", target.web_path, web.join("&"));
            }
        }
        // The absence form of the desk: the office's, or the coordinator's under the desk; the
        // teacher is chosen, not the target's page (FR-013).
        ("teacher-absence", Some(staff)) => {
            let base = if ctx.role == Role::Teacher { "cover/absences/new" } else { "absences/new" };
            target.id = None;
            // The name, for the apps: a coordinator may not read a colleague's staff record.
            target.query = [date.clone().map(|d| ("date", d)), Some(("staff", staff.to_string())), record.map(|f| ("staffName", f.name.clone()))].into_iter().flatten().collect();
            target.web_path = format!("{root}/{base}?staff={staff}{}", date.map(|d| format!("&date={d}")).unwrap_or_default());
        }
        // A teacher's timetable on a date opens their week, that day selected.
        ("staff-record", Some(staff)) if date.is_some() => {
            let day = date.unwrap_or_default();
            target.query = vec![("date", day.clone())];
            target.web_path = format!("{root}/office/staff/{staff}/timetable?date={day}");
        }
        ("timetable" | "child-timetable", Some(_)) if date.is_some() => {
            let day = date.unwrap_or_default();
            target.web_path = format!("{}?date={day}", target.web_path);
            target.query = vec![("date", day)];
        }
        ("group-notice", Some(group)) => {
            target.query = vec![("groups", group.to_string())];
            if let Some(r) = ctx.recipients {
                target.query.push(("recipients", r.as_str().to_string()));
                target.web_path.push_str(&format!("&recipients={}", r.as_str()));
            }
        }
        ("pupil-message", Some(student)) => target.query = vec![("student", student.to_string()), ("recipients", "guardians".to_string())],
        (_, _) => {
            if let Some(day) = date {
                target.query.push(("date", day));
            }
        }
    }
    target
}
