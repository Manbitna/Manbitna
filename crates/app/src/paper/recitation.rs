//! The memorisation sheets (061 US3, US4): what a recitation and a start sheet hold when printed,
//! and what typing them back records. Shared by the web and the API.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate, Utc};
use db::context::Request;
use db::paper::{self, Enrolment, Session};
use db::progress::{self, Chosen, Entry, SheetLesson};
use domain::paper::{Event, Kind, State, Word};
use domain::progress::{self as rules, Interval, Lesson, Preference, Unit};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::{Planned, Standing};

/// A pupil's lessons, newest first.
fn histories(lessons: Vec<(Uuid, Entry)>) -> HashMap<Uuid, Vec<Entry>> {
    let mut out: HashMap<Uuid, Vec<Entry>> = HashMap::new();
    for (student, entry) in lessons {
        out.entry(student).or_default().push(entry);
    }
    out
}

/// The newest assignment with repetitions still to do, and how many.
fn owed(history: &[Entry]) -> Option<(Uuid, u32)> {
    history.iter().find(|e| e.lesson.target > e.done).map(|e| (e.root_id, e.lesson.target - e.done))
}

/// What the sheet prints for one pupil. No passage is proposed without a chosen unit (FR-031).
fn printed_row(history: &[Entry], chosen: Option<Chosen>) -> Value {
    let new = chosen.and_then(|c| rules::suggested(history.iter().map(|e| &e.lesson), c.preference, c.start));
    let review = chosen
        .and_then(|c| history.iter().find(|e| e.lesson.mark.is_some()).map(|e| c.preference.containing(e.lesson.passage.from)))
        .filter(|r| Some(*r) != new);
    let pair = |i: Option<Interval>| i.map_or(Value::Null, |i| json!([i.from, i.to]));
    json!({
        "new": pair(new),
        "review": pair(review),
        "owed": owed(history).map_or(Value::Null, |(lesson, asked)| json!({ "lesson": lesson, "asked": asked })),
    })
}

/// What a sheet showed a pupil (FR-050).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Printed {
    pub new: Option<Interval>,
    pub review: Option<Interval>,
    pub owed: Option<(Uuid, u32)>,
}

pub fn printed(content: &Value, student: Uuid) -> Printed {
    printed_in(&content["rows"], student)
}

/// The same, from the rows alone, as a plan holds them.
pub fn printed_in(rows: &Value, student: Uuid) -> Printed {
    let row = &rows[student.to_string()];
    let number = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
    let passage = |v: &Value| Some(Interval { from: number(&v[0])?, to: number(&v[1])? }).filter(|i| rules::is_passage(*i));
    Printed {
        new: passage(&row["new"]),
        review: passage(&row["review"]),
        owed: row["owed"]["lesson"].as_str().and_then(|l| Uuid::parse_str(l).ok()).zip(number(&row["owed"]["asked"])),
    }
}

/// One teacher's memorisation sheets for the week, for the groups named: a recitation sheet per
/// session they take, and a start sheet per group for the pupils with no unit (US4 scenario 1). A
/// covering teacher gets none (FR-037).
pub async fn plan(
    req: &Request<'_>,
    staff: Uuid,
    week: (NaiveDate, NaiveDate),
    groups: &[Uuid],
    now: DateTime<Utc>,
) -> db::Result<Vec<Planned>> {
    let (from, to) = week;
    let sessions: Vec<Session> = paper::sessions(&req.tx, Some(staff), None, from, to, now)
        .await?
        .into_iter()
        .filter(|s| s.held && !s.cover && groups.contains(&s.group_id))
        .collect();
    let mut taught: Vec<Uuid> = sessions.iter().map(|s| s.group_id).collect();
    taught.sort_unstable();
    taught.dedup();
    let enrolments = paper::enrolments(&req.tx, &taught, from, to).await?;
    let students: Vec<Uuid> = enrolments.iter().map(|e| e.student_id).collect();
    let (lessons, chosen) = (progress::lessons_of(&req.tx, &students).await?, progress::chosen_of(&req.tx, &students).await?);
    let history = histories(lessons);
    let none = Vec::new();

    let mut out = Vec::new();
    for group in &taught {
        let missing: Vec<Enrolment> =
            enrolments.iter().filter(|e| e.group_id == *group && e.ends_on.is_none() && !chosen.contains_key(&e.student_id)).cloned().collect();
        if !missing.is_empty() {
            let label = sessions.iter().find(|s| s.group_id == *group).map(|s| s.group_label.clone()).unwrap_or_default();
            out.push(Planned {
                kind: Kind::Start,
                staff_id: staff,
                group_id: Some(*group),
                group_label: label,
                session_id: None,
                term_id: None,
                sessions: Vec::new(),
                students: missing,
                rows: Value::Null,
                extra: Map::new(),
            });
        }
    }
    for session in sessions {
        let pupils: Vec<Enrolment> = enrolments.iter().filter(|e| e.group_id == session.group_id && e.on(session.date)).cloned().collect();
        let rows: Map<String, Value> = pupils
            .iter()
            .map(|p| (p.student_id.to_string(), printed_row(history.get(&p.student_id).unwrap_or(&none), chosen.get(&p.student_id).copied())))
            .collect();
        out.push(Planned {
            kind: Kind::Recitation,
            staff_id: staff,
            group_id: Some(session.group_id),
            group_label: session.group_label.clone(),
            session_id: Some(session.id),
            term_id: None,
            sessions: vec![session],
            students: pupils,
            rows: Value::Object(rows),
            extra: Map::new(),
        });
    }
    Ok(out)
}

/// A grade as typed: one of the three words, or an exact mark (FR-023, FR-024).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grade {
    pub word: Option<Word>,
    pub mark: Option<u32>,
}

impl Grade {
    /// `None` for an empty field, `Err` for anything that is neither.
    pub fn parse(typed: &str) -> Result<Option<Grade>, ()> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Ok(None);
        }
        if let Some(word) = Word::parse(typed) {
            return Ok(Some(Grade { word: Some(word), mark: Some(u32::from(word.mark())) }));
        }
        let mark = arabic::digits::fold_digits(typed).parse::<u32>().ok().filter(|m| *m <= rules::MAX_MARK).ok_or(())?;
        Ok(Some(Grade { word: None, mark: Some(mark) }))
    }
}

/// One pupil's line of a recitation sheet. Empty fields record nothing.
#[derive(Clone, Debug, Default)]
pub struct RecitationRow {
    pub student: Uuid,
    /// Repetitions done of what was owed.
    pub done: Option<u32>,
    pub new: Option<Grade>,
    pub review: Option<Grade>,
    /// Repetitions to ask for next time.
    pub repeat: Option<u32>,
    /// Another passage, written by hand.
    pub other: Option<(Interval, rules::Kind, Option<Grade>)>,
}

impl RecitationRow {
    fn is_empty(&self) -> bool {
        self.done.is_none() && self.new.is_none() && self.review.is_none() && self.repeat.is_none() && self.other.is_none()
    }
}

/// One pupil's line of a start sheet.
#[derive(Clone, Copy, Debug, Default)]
pub struct StartRow {
    pub student: Uuid,
    pub unit: Option<Unit>,
    /// Verses only.
    pub size: Option<u32>,
    /// `(surah, verse)`.
    pub start: Option<(u32, u32)>,
}

/// What is wrong, and whose line; nothing is saved while there is any (FR-030).
pub type Errors = Vec<(Option<Uuid>, &'static str)>;

#[derive(Debug)]
pub enum Refused {
    Rows(Errors),
    Db(db::Error),
}

impl From<db::Error> for Refused {
    fn from(e: db::Error) -> Self {
        Refused::Db(e)
    }
}

pub(super) fn refuse(key: &'static str) -> Refused {
    Refused::Rows(vec![(None, key)])
}

/// The same for a row of the same post, so posting twice records once.
pub(super) fn derived(batch: Uuid, row: usize, column: u128) -> Uuid {
    Uuid::from_u128(batch.as_u128().wrapping_add((row as u128 + 1) << 32 | column))
}

pub(super) fn open(standing: &Standing, kind: Kind) -> Result<(), Refused> {
    if standing.sheet.kind != kind || standing.state == State::Replaced {
        return Err(refuse("paper-error-not-allowed"));
    }
    if standing.state == State::Entered {
        return Err(refuse("paper-error-sent"));
    }
    Ok(())
}

pub(super) async fn close(req: &Request<'_>, standing: &Standing, keep_open: bool, from_photo: bool, uuid: &impl Fn() -> Uuid) -> db::Result<()> {
    let sheet = standing.sheet.id;
    paper::record_entered(req, uuid(), sheet, from_photo).await?;
    if !keep_open {
        paper::record(req, &[(uuid(), sheet, Event::Finished)]).await?;
    }
    paper::audit_entered(req, sheet, standing.sheet.number, from_photo).await
}

/// The session of a recitation sheet, when its teacher may still be recorded for it (FR-036).
pub fn session_of(standing: &Standing, today: NaiveDate) -> Result<&Session, &'static str> {
    let session = standing.sessions.first().ok_or("paper-error-not-allowed")?;
    if session.staff_id != standing.sheet.staff_id {
        Err("paper-error-not-allowed")
    } else if !session.held {
        Err("paper-error-cancelled")
    } else if session.date > today {
        Err("paper-error-upcoming")
    } else {
        Ok(session)
    }
}

/// Records a whole recitation sheet in the teacher's name, or nothing.
pub async fn save(
    req: &Request<'_>,
    standing: &Standing,
    rows: &[RecitationRow],
    batch: Uuid,
    keep_open: bool,
    from_photo: bool,
    uuid: impl Fn() -> Uuid,
) -> Result<(), Refused> {
    paper::lock(req, standing.sheet.id).await?;
    open(standing, Kind::Recitation)?;
    let date = session_of(standing, req.actor.school.today).map_err(refuse)?.date;
    let rows: Vec<&RecitationRow> = rows.iter().filter(|r| !r.is_empty()).collect();
    if rows.is_empty() {
        return Err(refuse("paper-error-nothing"));
    }
    let listed = super::students_of(&standing.sheet);
    let students: Vec<Uuid> = rows.iter().map(|r| r.student).collect();
    let absent = progress::absent_on(&req.tx, &students, date).await?;
    let history = histories(progress::lessons_of(&req.tx, &students).await?);
    let mut errors = Errors::new();
    let mut lessons = Vec::new();
    let mut practice = Vec::new();
    for row in rows {
        let at = listed.iter().position(|s| *s == row.student);
        let Some(at) = at else {
            errors.push((Some(row.student), "paper-error-roster"));
            continue;
        };
        if absent.contains(&row.student) {
            errors.push((Some(row.student), "paper-error-absent"));
            continue;
        }
        let shown = printed(&standing.sheet.content, row.student);
        let mine = history.get(&row.student).map_or(&[][..], Vec::as_slice);
        let mut wrong = |key| errors.push((Some(row.student), key));
        if let Some(done) = row.done {
            // What is still owed now, not what was owed when printed.
            match shown.owed.and_then(|(lesson, _)| mine.iter().find(|e| e.root_id == lesson)) {
                Some(e) if done >= 1 && done <= e.lesson.target.saturating_sub(e.done) => practice.push((derived(batch, at, 1), e.root_id, done)),
                _ => wrong("paper-error-done"),
            }
        }
        let mut new = Vec::new();
        for (column, passage, kind, grade) in
            [(2, shown.new, rules::Kind::New, row.new), (3, shown.review, rules::Kind::Recent, row.review)]
        {
            let Some(grade) = grade else { continue };
            match passage {
                Some(passage) => new.push((column, passage, kind, Some(grade))),
                None => wrong("paper-error-passage"),
            }
        }
        if let Some((passage, kind, grade)) = row.other {
            new.push((4, passage, kind, grade));
        }
        // The repetitions asked belong to the new passage, else to whatever else was recited.
        let repeat = row.repeat.unwrap_or(0);
        if row.repeat.is_some() && (new.is_empty() || repeat == 0 || repeat > rules::MAX_REPETITIONS) {
            wrong("paper-error-repeat");
        }
        for (index, (column, passage, kind, grade)) in new.into_iter().enumerate() {
            let grade = grade.unwrap_or_default();
            lessons.push(SheetLesson {
                id: derived(batch, at, column),
                student: row.student,
                lesson: Lesson { passage, taught_on: date, kind, mark: grade.mark, errors: 0, prompts: 0, target: if index == 0 { repeat } else { 0 } },
                word: grade.word.map(Word::as_str),
            });
        }
    }
    if !errors.is_empty() {
        return Err(Refused::Rows(errors));
    }
    progress::record_many(req, standing.sheet.id, from_photo, &lessons).await?;
    progress::practise_many(req, standing.sheet.id, from_photo, date, &practice).await?;
    close(req, standing, keep_open, from_photo, &uuid).await?;
    Ok(())
}

/// Sets the units and starting places of a start sheet, or nothing. The sheet stays open while a
/// pupil on it still has no unit.
pub async fn save_start(req: &Request<'_>, standing: &Standing, rows: &[StartRow], from_photo: bool, uuid: impl Fn() -> Uuid) -> Result<(), Refused> {
    paper::lock(req, standing.sheet.id).await?;
    open(standing, Kind::Start)?;
    let listed = super::students_of(&standing.sheet);
    let chosen = progress::chosen_of(&req.tx, &listed).await?;
    let mut errors = Errors::new();
    let mut writes = BTreeMap::new();
    for row in rows.iter().filter(|r| r.unit.is_some() || r.start.is_some()) {
        if !listed.contains(&row.student) {
            errors.push((Some(row.student), "paper-error-roster"));
            continue;
        }
        let kept = chosen.get(&row.student).map(|c| c.preference);
        let preference = row.unit.map(|unit| Preference { unit, size: row.size.unwrap_or(1) }).or(kept);
        let Some(preference) = preference else {
            errors.push((Some(row.student), "paper-error-unit"));
            continue;
        };
        if preference.unit == Unit::Verses && row.unit.is_some() && !row.size.is_some_and(|s| (1..=rules::MAX_GROUP).contains(&s)) {
            errors.push((Some(row.student), "paper-error-unit"));
            continue;
        }
        let start = match row.start {
            None => None,
            Some((surah, verse)) => match rules::verses(surah, verse, verse) {
                Some(at) => Some(at.from),
                None => {
                    errors.push((Some(row.student), "paper-error-passage"));
                    continue;
                }
            },
        };
        writes.insert(row.student, (preference, start));
    }
    if !errors.is_empty() {
        return Err(Refused::Rows(errors));
    }
    if writes.is_empty() {
        return Err(refuse("paper-error-nothing"));
    }
    let keep_open = listed.iter().any(|s| !chosen.contains_key(s) && !writes.contains_key(s));
    for (student, (preference, start)) in writes {
        progress::set_preference_from(req, uuid(), student, preference, start, Some((standing.sheet.id, from_photo))).await?;
    }
    close(req, standing, keep_open, from_photo, &uuid).await?;
    Ok(())
}
