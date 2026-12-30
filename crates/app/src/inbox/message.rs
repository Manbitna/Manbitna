//! Feature 050 (FR-019): the line and detail rows of a notification, from facts about its source.
//! The approved wording is `specs/050-email-notifications/contracts/content.md`.

use chrono::{Datelike, NaiveDate, NaiveTime};
use i18n::{Args, Gender, Translator};

use crate::render::SchoolFormat;
pub use domain::message::{Facts, Kind, Person, Sender, Variant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub line: String,
    /// (label, value), in order.
    pub details: Vec<(String, String)>,
}

#[derive(Clone, Copy)]
enum Field {
    Child,
    SentToday,
    SentAt,
    Place,
    Title,
    From,
    Activity,
    Was,
    Now,
    Group,
    Date,
    Deadline,
    Hours,
    Start,
    Session,
    Room,
    Status,
    News,
    Teacher,
    Required,
    Conversation,
    Decision,
    Substitute,
    Absent,
    Sessions,
    Count,
    AbsenceStatus,
}

/// How a row's line writes its date.
#[derive(Clone, Copy)]
enum DateStyle {
    /// «السبت 16 يناير»
    Weekday,
    /// «13 يناير»
    DayMonth,
    /// «اليوم», «غدًا», else the weekday style.
    Near,
}

fn slug(kind: Kind) -> &'static str {
    use Kind::*;
    match kind {
        Kind::UrgentRequest => "urgent-request",
        Kind::UrgentCancelled => "urgent-cancelled",
        Kind::UrgentNotice => "urgent-notice",
        Kind::ActivityChange => "activity-change",
        Kind::Notice => "notice",
        Kind::Request => "request",
        Kind::ExtraFamily => "extra-family",
        Kind::SessionFamily => "session-family",
        Kind::Invitation => "invitation",
        Kind::Supervisor => "supervisor",
        Kind::Attendance => "attendance",
        Kind::Arrival => "arrival",
        Kind::Progress => "progress",
        Kind::Note => "note",
        Kind::NoteAnswer => "note-answer",
        Kind::ThreadReply => "thread",
        Kind::Conversation => "conversation",
        Kind::Decision => "decision",
        Kind::Cover => "cover",
        Kind::Absence => "absence",
        Kind::OfficeSession => "office-session",
        Kind::Register => "register",
        Kind::ExtraTeacher => "extra-teacher",
        Kind::NoteReply => "note-reply",
        Kind::UrgentStaffNotice => "urgent-staff-notice",
        Kind::StaffNotice => "staff-notice",
        Kind::AbsenceReported => "absence-reported",
        Kind::TeacherCancel => "teacher-cancel",
        Kind::Escalation => "escalation",
        Kind::ExtraDirection => "extra-direction",
        Kind::NoteDirection => "note-direction",
        Kind::NewSuggestion => "new-suggestion",
        Kind::Enquiry => "enquiry",
        Kind::PresenceAnswered => "presence-answered",
        Kind::ActivityReply => "activity-reply",
        Kind::TuitionPayment => "tuition-payment",
    }
}

fn date_style(kind: Kind) -> DateStyle {
    match kind {
        Kind::Absence | Kind::AbsenceReported | Kind::ExtraTeacher | Kind::ExtraDirection => {
            DateStyle::DayMonth
        }
        Kind::SessionFamily | Kind::Cover | Kind::OfficeSession | Kind::TeacherCancel => {
            DateStyle::Near
        }
        _ => DateStyle::Weekday,
    }
}

fn fields(kind: Kind) -> &'static [Field] {
    use Field::*;
    match kind {
        Kind::UrgentRequest => &[Child, SentToday, Place],
        Kind::UrgentCancelled => &[Child, SentToday],
        Kind::UrgentNotice
        | Kind::Notice
        | Kind::UrgentStaffNotice
        | Kind::StaffNotice
        | Kind::ThreadReply
        | Kind::Enquiry => &[Title, From],
        Kind::ActivityChange => &[Child, Activity, Was, Now],
        Kind::Request => &[Child, Deadline, Place],
        Kind::ExtraFamily => &[Child, Group, Date, Hours, Room],
        Kind::SessionFamily => &[Child, Group, Date, Hours],
        Kind::Invitation => &[Child, Activity, Date, Hours],
        Kind::Supervisor => &[Activity, Date, Hours],
        Kind::Attendance => &[Child, Group, Date, Session, Status],
        Kind::Arrival => &[Child, Date, Start],
        Kind::Progress => &[Child, News, Teacher],
        Kind::Note => &[Child, Teacher, Date, Required],
        Kind::NoteAnswer | Kind::NoteDirection => &[Child, Teacher],
        Kind::Conversation => &[Conversation, From],
        Kind::Decision => &[Title, Decision],
        Kind::Cover => &[Group, Date, Hours, Room, Substitute, Absent],
        Kind::Absence => &[Date, AbsenceStatus],
        Kind::OfficeSession => &[Group, Date, Hours],
        Kind::Register => &[Group, Date, Session],
        Kind::ExtraTeacher => &[Group, Date, Hours, Room],
        Kind::NoteReply => &[Child, From],
        Kind::AbsenceReported => &[Absent, Date, Sessions],
        Kind::TeacherCancel => &[Teacher, Group, Date, Hours],
        Kind::Escalation => &[Child, SentAt],
        Kind::ExtraDirection => &[Teacher, Group, Date, Hours],
        Kind::NewSuggestion => &[Count],
        Kind::PresenceAnswered => &[Child],
        Kind::ActivityReply => &[Activity, Count],
        Kind::TuitionPayment => &[],
    }
}

fn suffix(variant: Variant) -> &'static str {
    use Variant::*;
    match variant {
        Variant::Published => "",
        Variant::Corrected => "-corrected",
        Variant::Reminded => "-reminded",
        Variant::Changed => "-changed",
        Variant::Cancelled => "-cancelled",
        Variant::Restored => "-restored",
        Variant::Call => "-call",
        Variant::Direction => "-direction",
        Variant::FamilyReply => "-family",
        Variant::Absent => "-absent",
        Variant::Adopted => "-adopted",
        Variant::Deferred => "-deferred",
        Variant::Withdrawn => "-withdrawn",
        Variant::Assigned => "-assigned",
    }
}

struct Writer<'a> {
    tr: Translator,
    fmt: &'a SchoolFormat,
    today: NaiveDate,
}

fn gender(female: bool) -> Gender {
    if female { Gender::Female } else { Gender::Male }
}

impl Writer<'_> {
    fn text(&self, key: &str, args: Args<'_>) -> Option<String> {
        i18n::catalog().format_exact(self.tr.lang, key, Some(&args), self.tr.digits)
    }

    fn weekday(&self, d: NaiveDate) -> String {
        format!(
            "{} {}",
            self.tr
                .t(&format!("weekday-{}", d.weekday().number_from_monday())),
            self.fmt.day_month(d)
        )
    }

    fn near(&self, d: NaiveDate) -> Option<String> {
        if d == self.today {
            Some(self.tr.t("notify-today"))
        } else {
            (Some(d) == self.today.succ_opt()).then(|| self.tr.t("notify-tomorrow"))
        }
    }

    fn date(&self, d: NaiveDate, style: DateStyle) -> String {
        match style {
            DateStyle::Weekday => self.weekday(d),
            DateStyle::DayMonth => self.fmt.day_month(d),
            DateStyle::Near => self.near(d).unwrap_or_else(|| self.weekday(d)),
        }
    }

    fn time(&self, t: NaiveTime) -> String {
        self.fmt.digits(&t.format("%H:%M").to_string())
    }

    fn teacher(&self, p: &Person) -> Option<String> {
        self.text(
            "notify-teacher",
            Args::new()
                .str("name", p.first.clone())
                .gender(gender(p.female)),
        )
    }

    fn label(&self, key: &str, female: bool) -> Option<String> {
        self.text(key, Args::new().gender(gender(female)))
    }

    /// A row of the details; `None` leaves it out.
    fn detail(&self, kind: Kind, f: &Facts, field: Field) -> Option<(String, String)> {
        let child_female = f.child.as_ref().is_some_and(|p| p.female);
        let date =
            |d: Option<NaiveDate>| d.map(|d| self.near(d).unwrap_or_else(|| self.weekday(d)));
        let at = |d: Option<NaiveDate>, t: Option<NaiveTime>| {
            Some(format!(
                "{}{}{}",
                date(d)?,
                self.tr.t("notify-comma"),
                self.time(t?)
            ))
        };
        let (label, female, value) = match field {
            Field::Child => (
                "notify-label-child",
                child_female,
                f.child.as_ref().map(|p| p.full.clone()),
            ),
            Field::SentToday => (
                "notify-label-time",
                false,
                f.date
                    .zip(f.start)
                    .map(|(d, t)| format!("{} {}", self.date(d, DateStyle::Near), self.time(t))),
            ),
            Field::SentAt => (
                "notify-label-time",
                false,
                f.start.and_then(|t| {
                    self.text("notify-sent-at", Args::new().str("time", self.time(t)))
                }),
            ),
            Field::Place => ("notify-label-place", false, f.place.clone()),
            Field::Title => ("notify-label-title", false, f.title.clone()),
            Field::From => (
                "notify-label-from",
                false,
                match (&f.teacher, f.sender) {
                    (Some(p), _) => self.teacher(p),
                    (None, Some(Sender::Office)) => Some(self.tr.t("notify-office")),
                    // A note reply is from this pupil's guardian; a thread names "a guardian".
                    (None, Some(Sender::Guardian)) => Some(self.tr.t(if kind == Kind::NoteReply {
                        "notify-guardian"
                    } else {
                        "notify-a-guardian"
                    })),
                    (None, None) => None,
                },
            ),
            Field::Activity => ("notify-label-activity", false, f.name.clone()),
            Field::Was => ("notify-label-was", false, at(f.old_date, f.old_start)),
            Field::Now => (
                "notify-label-now",
                false,
                at(f.date, f.start).filter(|_| f.variant == Variant::Changed),
            ),
            Field::Group => ("notify-label-group", false, f.group.clone()),
            Field::Date => (
                "notify-label-date",
                false,
                f.date.map(|d| match kind {
                    // The office and teacher rows spell the weekday out; the near words are for the others.
                    Kind::Absence
                    | Kind::AbsenceReported
                    | Kind::ExtraTeacher
                    | Kind::ExtraDirection
                    | Kind::Invitation
                    | Kind::Supervisor
                    | Kind::ExtraFamily => self.weekday(d),
                    _ => self.date(d, DateStyle::Near),
                }),
            ),
            Field::Deadline => (
                "notify-label-date",
                false,
                f.date.and_then(|d| {
                    self.text("notify-before", Args::new().str("date", self.weekday(d)))
                }),
            ),
            Field::Hours => (
                "notify-label-time",
                false,
                f.start
                    .zip(f.end)
                    .map(|(a, b)| self.fmt.time_range(a, b)),
            ),
            Field::Start => ("notify-label-time", false, f.start.map(|t| self.time(t))),
            Field::Session => (
                "notify-label-time",
                false,
                f.start.and_then(|t| {
                    self.text("notify-session-at", Args::new().str("time", self.time(t)))
                }),
            ),
            Field::Room => ("notify-label-room", false, f.room.clone()),
            Field::Status => (
                "notify-label-status",
                false,
                self.label(
                    if f.variant == Variant::Absent {
                        "notify-status-absent"
                    } else {
                        "notify-status-late"
                    },
                    child_female,
                ),
            ),
            Field::AbsenceStatus => (
                "notify-label-status",
                false,
                Some(self.tr.t(if f.variant == Variant::Withdrawn {
                    "notify-status-withdrawn"
                } else {
                    "notify-status-confirmed"
                })),
            ),
            Field::News => ("notify-label-news", false, f.news.clone()),
            Field::Teacher => (
                "notify-label-teacher",
                false,
                f.teacher.as_ref().and_then(|p| self.teacher(p)),
            ),
            Field::Required => (
                "notify-label-required",
                false,
                f.ack_wanted.then(|| self.tr.t("notify-please-acknowledge")),
            ),
            Field::Conversation => ("notify-label-conversation", false, f.name.clone()),
            Field::Decision => (
                "notify-label-decision",
                false,
                Some(self.tr.t(if f.variant == Variant::Deferred {
                    "notify-decision-deferred-word"
                } else {
                    "notify-decision-adopted-word"
                })),
            ),
            Field::Substitute => (
                "notify-label-substitute",
                f.substitute.as_ref().is_some_and(|p| p.female),
                f.substitute.as_ref().and_then(|p| self.teacher(p)),
            ),
            Field::Absent => (
                "notify-label-absent",
                f.teacher.as_ref().is_some_and(|p| p.female),
                f.teacher.as_ref().and_then(|p| self.teacher(p)),
            ),
            Field::Sessions => (
                "notify-label-sessions",
                false,
                f.count
                    .and_then(|n| self.text("notify-sessions", Args::new().num("count", n))),
            ),
            Field::Count => (
                "notify-label-count",
                false,
                f.count.map(|n| self.fmt.digits(&n.to_string())),
            ),
        };
        Some((self.label(label, female)?, value?))
    }
}

/// Research R7: a lock screen keeps the start of a long title; the details keep all of it.
const LINE_TITLE: usize = 60;

fn cut(name: &str) -> String {
    match name.char_indices().nth(LINE_TITLE) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.to_owned(),
    }
}

/// `None` when a fact the line needs is missing: the caller then sends the general line.
pub fn render(
    kind: Kind,
    f: &Facts,
    tr: Translator,
    fmt: &SchoolFormat,
    today: NaiveDate,
) -> Option<Message> {
    let w = Writer { tr, fmt, today };
    let mut key = format!("notify-{}{}", slug(kind), suffix(f.variant));
    if kind == Kind::ThreadReply {
        key = format!(
            "notify-thread-{}",
            if f.sender? == Sender::Office {
                "office"
            } else {
                "guardian"
            }
        );
    }
    let mut args = Args::new();
    if let Some(p) = &f.child {
        args = args.str("child", p.first.clone());
    }
    // `$gender` is the teacher's where the line names one, else the child's.
    if let Some(p) = f.teacher.as_ref().or(f.child.as_ref()) {
        args = args.gender(gender(p.female));
    }
    if let Some(p) = &f.teacher {
        args = args.str("teacher", w.teacher(p)?);
    }
    let name = match kind {
        Kind::UrgentNotice
        | Kind::Notice
        | Kind::UrgentStaffNotice
        | Kind::StaffNotice
        | Kind::ThreadReply
        | Kind::Enquiry => {
            if f.title.is_none() {
                key.push_str("-untitled");
            }
            f.title.as_ref()
        }
        _ => f.name.as_ref().or(f.group.as_ref()),
    };
    if let Some(name) = name {
        args = args.str("name", cut(name));
    }
    if let Some(d) = f.date {
        args = args.str("date", w.date(d, date_style(kind)));
    }
    if let Some(t) = f.start {
        args = args.str("time", w.time(t));
    }
    if let Some(n) = f.count {
        args = args.num("count", n);
    }
    Some(Message {
        line: w.text(&key, args)?,
        details: fields(kind)
            .iter()
            .filter_map(|field| w.detail(kind, f, *field))
            .collect(),
    })
}
