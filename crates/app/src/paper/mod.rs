//! Teachers on paper (061): what the web, the API and the assistant share, so the three cannot differ.
//! Every function expects the caller to have asked the policy (`ManagePaper`).

pub mod code;
pub mod extras;
pub mod print;
pub mod recitation;
pub mod web;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use db::context::Request;
use db::paper::{self, Enrolment, Filter, NewSheet, Session, Sheet};
use db::registers::{self, MarkOpInput, SheetSource, SubmitInput, SyncBatchInput};
use domain::attendance::Mark;
use domain::paper::{Event, Kind, State, landing, missing_pages, pages, returned_pages, state};
use i18n::Translator;
use serde_json::{Value, json};
use uuid::Uuid;

/// The school week that holds `day`: seven days from the school's first day of the week.
pub fn week_of(day: NaiveDate) -> (NaiveDate, NaiveDate) {
    // shortcut: the week starts on Sunday, as every school of the pilot does; read the school's
    // weekend here once one differs.
    let start = day - chrono::Days::new(u64::from(day.weekday().num_days_from_sunday()));
    (start, start + chrono::Days::new(6))
}

/// The list's views, the same on the web and the phones (068 FR-003); the first is the default.
pub const VIEWS: [&str; 4] = ["waiting", "not_returned", "unprinted", "entered"];

pub fn in_view(view: &str, state: State) -> bool {
    match view {
        "not_returned" => state == State::NotReturned,
        "unprinted" => state == State::Unprinted,
        "entered" => state == State::Entered,
        // What waits, and this week's sheets still out.
        _ => state.waiting() || state == State::WithTeacher,
    }
}

/// What is still missing from a sheet, as `(kind, words)`: the phones' chip and the web's state cell.
pub fn chip(tr: Translator, today: NaiveDate, s: &Standing) -> (&'static str, String) {
    let day = |d: NaiveDate| tr.t(&format!("weekday-{}", d.weekday().number_from_monday()));
    let partly = s.sessions.iter().find(|x| x.held && !x.submitted && x.date <= today).filter(|_| s.sessions.iter().any(|x| x.submitted));
    match (s.state, partly) {
        (State::WithTeacher | State::Returned, Some(x)) => ("waiting", tr.t_args("paper-chip-left", &i18n::Args::new().str("day", day(x.date)))),
        (State::Returned, None) => ("waiting", tr.t("paper-chip-to-enter")),
        (State::NotReturned, _) => ("missing", tr.t("paper-state-not-returned")),
        (State::Entered, _) => ("done", tr.t("paper-state-entered")),
        (state, _) => ("with_teacher", web::state_label(tr, state)),
    }
}

fn ids(content: &Value, key: &str) -> Vec<Uuid> {
    content[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect()
}

pub fn students_of(sheet: &Sheet) -> Vec<Uuid> {
    ids(&sheet.content, "students")
}

pub fn sessions_of(sheet: &Sheet) -> Vec<Uuid> {
    ids(&sheet.content, "sessions")
}

/// A sheet with what is left of it.
#[derive(Debug)]
pub struct Standing {
    pub sheet: Sheet,
    pub state: State,
    /// The sessions of an attendance sheet, as they stand today.
    pub sessions: Vec<Session>,
    pub pages: u8,
}

impl Standing {
    /// The sessions still to send, the ones already over first in line.
    pub fn open(&self) -> impl Iterator<Item = &Session> {
        self.sessions.iter().filter(|s| s.held && !s.submitted)
    }
}

/// The sheets a filter names, each with its state, in one query for the sheets and one for their
/// sessions.
pub async fn standings(req: &Request<'_>, filter: Filter, now: DateTime<Utc>) -> db::Result<Vec<Standing>> {
    let sheets = paper::sheets(&req.tx, filter).await?;
    let wanted: Vec<Uuid> = sheets.iter().flat_map(sessions_of).collect();
    let today = req.actor.school.today;
    let sessions = match wanted.is_empty() {
        true => Vec::new(),
        false => paper::sessions(&req.tx, None, Some(&wanted), today, today, now).await?,
    };
    let by_id: HashMap<Uuid, &Session> = sessions.iter().map(|s| (s.id, s)).collect();
    Ok(sheets
        .into_iter()
        .map(|sheet| {
            let sessions: Vec<Session> = sessions_of(&sheet).iter().filter_map(|id| by_id.get(id).map(|s| (*s).clone())).collect();
            let pages = pages(sheet.kind, students_of(&sheet).len());
            // A memorisation sheet is left until it is finished: due from the session's end, and at once
            // for a start sheet (data-model.md, "Due and left"). Exercises, term and availability sheets
            // are due from `ends_on`.
            let (left, due) = match sheet.kind {
                Kind::Attendance => (
                    sessions.iter().filter(|s| s.held && !s.submitted).count(),
                    sessions.iter().filter(|s| s.held && !s.submitted && s.over).count(),
                ),
                Kind::Recitation => (1, usize::from(sessions.iter().any(|s| s.over))),
                Kind::Start => (1, 1),
                Kind::Exercises | Kind::Term | Kind::Availability => (1, usize::from(sheet.ends_on <= today)),
            };
            let state = state(&sheet.events, pages, left, due);
            Standing { sheet, state, sessions, pages }
        })
        .collect())
}

pub async fn standing(req: &Request<'_>, id: Uuid, now: DateTime<Utc>) -> db::Result<Option<Standing>> {
    Ok(standings(req, Filter { id: Some(id), ..Filter::default() }, now).await?.into_iter().next())
}

/// What one sheet to print holds before it has a number.
#[derive(Debug)]
pub struct Planned {
    pub kind: Kind,
    pub staff_id: Uuid,
    /// `None` for availability sheets only.
    pub group_id: Option<Uuid>,
    pub group_label: String,
    /// Set for the one session a substitute covers (FR-037) or a recitation sheet.
    pub session_id: Option<Uuid>,
    /// Set for term and availability sheets when tied to a term.
    pub term_id: Option<Uuid>,
    pub sessions: Vec<Session>,
    pub students: Vec<Enrolment>,
    /// What the sheet shows each pupil beyond their name; null for attendance.
    pub rows: Value,
    /// Additional frozen content keys (e.g. `exercises`, `labels`).
    pub extra: serde_json::Map<String, Value>,
}

impl Planned {
    fn content(&self) -> Value {
        let mut content = json!({
            "students": self.students.iter().map(|s| s.student_id).collect::<Vec<_>>(),
            "sessions": self.sessions.iter().map(|s| s.id).collect::<Vec<_>>(),
        });
        if !self.rows.is_null() {
            content["rows"] = self.rows.clone();
        }
        if let Some(obj) = content.as_object_mut() {
            for (k, v) in &self.extra {
                obj.insert(k.clone(), v.clone());
            }
        }
        content
    }
}

/// The attendance sheets of one teacher's week: one per group they teach, one per session they cover.
pub async fn plan_attendance(req: &Request<'_>, staff: Uuid, week: (NaiveDate, NaiveDate), now: DateTime<Utc>) -> db::Result<Vec<Planned>> {
    let (from, to) = week;
    let expected: HashSet<Uuid> = paper::expected(&req.tx, from, to).await?.into_iter().collect();
    let sessions: Vec<Session> =
        paper::sessions(&req.tx, Some(staff), None, from, to, now).await?.into_iter().filter(|s| s.held && expected.contains(&s.id)).collect();
    let groups: Vec<Uuid> = sessions.iter().map(|s| s.group_id).collect::<HashSet<_>>().into_iter().collect();
    let enrolments = paper::enrolments(&req.tx, &groups, from, to).await?;
    let mut planned: Vec<Planned> = Vec::new();
    for session in sessions {
        let single = session.cover.then_some(session.id);
        match planned.iter_mut().find(|p| p.group_id == Some(session.group_id) && p.session_id == single) {
            Some(p) => p.sessions.push(session),
            None => planned.push(Planned {
                kind: Kind::Attendance,
                staff_id: staff,
                group_id: Some(session.group_id),
                group_label: session.group_label.clone(),
                session_id: single,
                term_id: None,
                sessions: vec![session],
                students: Vec::new(),
                rows: Value::Null,
                extra: serde_json::Map::new(),
            }),
        }
    }
    for p in &mut planned {
        let mut seen = HashSet::new();
        p.students = enrolments
            .iter()
            .filter(|e| Some(e.group_id) == p.group_id && p.sessions.iter().any(|s| e.on(s.date)) && seen.insert(e.student_id))
            .cloned()
            .collect();
    }
    planned.sort_by_key(|p| (p.sessions.first().map(|s| (s.date, s.start)), p.group_id));
    Ok(planned)
}

/// How many sheets are due back, or back, and not entered: the figure of the menu entry (061 FR-004).
pub async fn to_enter(req: &Request<'_>, now: DateTime<Utc>) -> db::Result<i64> {
    let from = Some(week_of(req.actor.school.today).0 - chrono::Days::new(56));
    let found = standings(req, Filter { from, ..Filter::default() }, now).await?;
    Ok(found.iter().filter(|s| matches!(s.state, State::NotReturned | State::Returned)).count() as i64)
}

/// The sheet to print for a plan: the newest copy while it still shows the same thing, else a new one. Nothing is
/// retired: every copy stays enterable (FR-052). `existing` holds only the newest copies.
pub async fn sheet_for(
    req: &Request<'_>,
    planned: &Planned,
    week: (NaiveDate, NaiveDate),
    existing: &[Sheet],
    new_id: Uuid,
) -> db::Result<(Uuid, i32)> {
    let content = planned.content();
    let same = |h: &&Sheet| {
        h.kind == planned.kind
            && h.staff_id == planned.staff_id
            && h.group_id == planned.group_id
            && h.session_id == planned.session_id
            && h.term_id == planned.term_id
            && h.content == content
    };
    if let Some(h) = existing.iter().find(same) {
        return Ok((h.id, h.number));
    }
    let number = paper::create(
        req,
        &NewSheet {
            id: new_id,
            kind: planned.kind,
            staff_id: planned.staff_id,
            group_id: planned.group_id,
            session_id: planned.session_id,
            term_id: planned.term_id,
            starts_on: week.0,
            ends_on: week.1,
            content: &content,
        },
    )
    .await?;
    Ok((new_id, number))
}

/// One day of an attendance sheet, as typed.
#[derive(Debug)]
pub struct Column {
    pub session_id: Uuid,
    pub batch_id: Uuid,
    /// The last row of the column was crossed (FR-019).
    pub taken: bool,
    /// Confirmed from an on-device photo reading (060 FR-024).
    pub from_photo: bool,
    pub exceptions: Vec<(Uuid, Mark)>,
}

#[derive(Debug)]
pub enum Refused {
    /// Not on this sheet, or the teacher does not take it (FR-036).
    NotAllowed,
    Cancelled,
    Upcoming,
    AlreadySent,
    NotTaken,
    /// A pupil who was not in the group that day.
    NotOnRoster,
    Register(registers::Refusal),
    Db(db::Error),
}

impl From<db::Error> for Refused {
    fn from(e: db::Error) -> Self {
        Refused::Db(e)
    }
}

/// What sending a column would do (US1 scenario 5).
#[derive(Debug)]
pub struct Review {
    pub session: Session,
    pub present: usize,
    pub exceptions: Vec<(Uuid, String, Mark)>,
    /// Families are alerted: entered on the day itself (FR-021).
    pub alerts: bool,
}

/// Checks a typed column against the sheet and the day's roster; writes nothing.
pub async fn review(req: &Request<'_>, standing: &Standing, column: &Column) -> Result<(Review, Vec<Enrolment>), Refused> {
    let session = standing.sessions.iter().find(|s| s.id == column.session_id).ok_or(Refused::NotAllowed)?;
    if session.staff_id != standing.sheet.staff_id {
        return Err(Refused::NotAllowed);
    }
    let today = req.actor.school.today;
    if !session.held {
        return Err(Refused::Cancelled);
    }
    if session.submitted {
        return Err(Refused::AlreadySent);
    }
    if session.date > today {
        return Err(Refused::Upcoming);
    }
    if !column.taken {
        return Err(Refused::NotTaken);
    }
    let roster: Vec<Enrolment> =
        paper::enrolments(&req.tx, &[session.group_id], session.date, session.date).await?.into_iter().filter(|e| e.on(session.date)).collect();
    let mut exceptions = Vec::with_capacity(column.exceptions.len());
    for (student, mark) in &column.exceptions {
        let pupil = roster.iter().find(|e| e.student_id == *student).ok_or(Refused::NotOnRoster)?;
        exceptions.push((*student, pupil.name.clone(), *mark));
    }
    let present = roster.len() - exceptions.len();
    Ok((Review { session: session.clone(), present, exceptions, alerts: session.date == today }, roster))
}

/// Sends one session in the teacher's name through 004's own submission (research R8). `uuid` makes
/// the ids of the register rows.
pub async fn send(req: &Request<'_>, standing: &Standing, column: &Column, now: DateTime<Utc>, uuid: impl Fn() -> Uuid) -> Result<Review, Refused> {
    let (review, roster) = review(req, standing, column).await?;
    let marked: HashMap<Uuid, Mark> = column.exceptions.iter().copied().collect();
    let ops = roster
        .iter()
        .enumerate()
        .map(|(i, e)| MarkOpInput {
            // Derived from the batch, so posting the same form twice is one submission.
            op_id: Uuid::from_u128(column.batch_id.as_u128().wrapping_add((i as u128 + 1) << 32)),
            student_id: e.student_id,
            mark: Some(marked.get(&e.student_id).copied().unwrap_or(Mark::Present)),
            from_mark: None,
            marked_at: now,
        })
        .collect();
    let sheet = standing.sheet.id;
    registers::sync_batch(
        req,
        &SyncBatchInput {
            session_id: column.session_id,
            batch_id: column.batch_id,
            new_register_id: uuid(),
            ops,
            submit: Some(SubmitInput {
                submitted_at: now,
                student_ids: roster.iter().map(|e| e.student_id).collect(),
                // Read only when the correction window has closed.
                late_reason: Some(format!("#{}", standing.sheet.number)),
            }),
            now,
            sheet: Some(SheetSource { id: sheet, quiet: !review.alerts, from_photo: column.from_photo }),
        },
    )
    .await
    .map_err(Refused::Register)?;
    paper::record_entered(req, uuid(), sheet, column.from_photo).await?;
    paper::audit_entered(req, sheet, standing.sheet.number, column.from_photo).await?;
    Ok(review)
}

/// What a scanned link or a typed number names (060 R2, 061 FR-049).
#[derive(Debug)]
pub enum ResolvedTarget {
    Sheet(Standing, Option<u8>),
    /// `form`: 1 = behaviour slip (director only), 2 = request; `staff_id`/`teacher` are `None` if teacher left.
    Form { form: u8, staff_id: Option<Uuid>, teacher: Option<String> },
}

/// Resolves a scanned link (sheet or unnumbered form) or typed sheet number. A code of another school,
/// an altered one, or a behaviour slip scanned by a non-director answers `None`.
pub async fn resolve_any(req: &Request<'_>, secret: &str, typed: &str, now: DateTime<Utc>) -> db::Result<Option<ResolvedTarget>> {
    let typed = typed.trim();
    if let Some(payload) = code::payload_of(typed) {
        return Ok(match code::read(secret, req.actor.school_id, payload) {
            Some(code::Target::Sheet { id, page, .. }) => standing(req, id, now).await?.map(|s| ResolvedTarget::Sheet(s, Some(page))),
            Some(code::Target::Form { staff, form }) => {
                if form == 1 && req.actor.role != domain::Role::Director {
                    return Ok(None);
                }
                if form != 1 && form != 2 {
                    return Ok(None);
                }
                let teacher = paper::teachers(&req.tx, req.actor.school.today).await?.into_iter().find(|t| t.staff_id == staff);
                Some(ResolvedTarget::Form {
                    form,
                    staff_id: teacher.as_ref().map(|t| t.staff_id),
                    teacher: teacher.map(|t| t.name),
                })
            }
            None => None,
        });
    }
    // A number as a hand types it, in either digits.
    let Ok(number) = arabic::digits::fold_digits(typed).parse::<i32>() else { return Ok(None) };
    let found = standings(req, Filter { number: Some(number), ..Filter::default() }, now).await?;
    Ok(found.into_iter().next().map(|s| ResolvedTarget::Sheet(s, None)))
}

/// The sheet a scanned link or a typed number names, with the page when a link says it. A code of
/// another school, an altered one and a form's all answer `None`.
pub async fn resolve(req: &Request<'_>, secret: &str, typed: &str, now: DateTime<Utc>) -> db::Result<Option<(Standing, Option<u8>)>> {
    Ok(match resolve_any(req, secret, typed, now).await? {
        Some(ResolvedTarget::Sheet(standing, page)) => Some((standing, page)),
        _ => None,
    })
}

/// What to say first when a sheet is opened or checked in (FR-048), as message keys.
pub fn warnings(standing: &Standing, today: NaiveDate) -> Vec<&'static str> {
    let mut out = Vec::new();
    if standing.state == State::Entered {
        out.push("paper-warning-entered");
    }
    if standing.sheet.starts_on > week_of(today).1 {
        out.push("paper-warning-next-week");
    }
    if !returned_pages(&standing.sheet.events).is_empty() && !missing_pages(&standing.sheet.events, standing.pages).is_empty() {
        out.push("paper-warning-page-missing");
    }
    out
}

/// The session the entry opens on.
pub fn landing_session(standing: &Standing, today: NaiveDate) -> Option<Uuid> {
    let days: Vec<(NaiveDate, bool)> = standing.sessions.iter().map(|s| (s.date, s.held && !s.submitted)).collect();
    landing(&days, today).map(|i| standing.sessions[i].id)
}

/// Marks a page returned, or every page when only the number is known. A page already in, or a sheet
/// that is entered, changes nothing.
pub async fn check_in(req: &Request<'_>, standing: &Standing, page: Option<u8>, uuid: impl Fn() -> Uuid) -> db::Result<bool> {
    if standing.state == State::Entered {
        return Ok(false);
    }
    let missing = missing_pages(&standing.sheet.events, standing.pages);
    let events: Vec<_> = missing.into_iter().filter(|p| page.is_none_or(|wanted| wanted == *p)).map(|p| (uuid(), standing.sheet.id, Event::Returned(p))).collect();
    if events.is_empty() {
        return Ok(false);
    }
    paper::record(req, &events).await?;
    paper::audit_sheet(req, paper::actions::RETURNED, standing.sheet.id, standing.sheet.number).await?;
    Ok(true)
}

pub async fn undo_return(req: &Request<'_>, standing: &Standing, uuid: impl Fn() -> Uuid) -> db::Result<()> {
    if returned_pages(&standing.sheet.events).is_empty() {
        return Ok(());
    }
    paper::record(req, &[(uuid(), standing.sheet.id, Event::ReturnUndone)]).await?;
    paper::audit_sheet(req, paper::actions::RETURNED, standing.sheet.id, standing.sheet.number).await
}

/// What the day's pile has and lacks: the sheets already back, and those still expected.
pub fn pile(standings: &[Standing]) -> (Vec<&Standing>, Vec<&Standing>) {
    let of = |state| standings.iter().filter(|s| s.state == state).collect();
    (of(State::Returned), of(State::NotReturned))
}
