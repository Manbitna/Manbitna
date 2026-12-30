//! Server logging (feature 032, `specs/032-observability/contracts/log-fields.md`).
//!
//! An [`Entry`] can only hold what the contract allows: numbers, UUIDs, enum names and a route
//! template. There is no free-text field and no way to format a message into one, so a log line
//! cannot carry a name, an address, SQL or a body by construction. Error text enters only as an
//! [`ErrorClass`]. The port is [`LogSink`]; the Worker writes to Workers Logs, the demo build keeps
//! its own ring ([`crate::demo::log`]), and tests collect lines in a [`MemorySink`].
//!
//! Nothing here depends on the Workers runtime, so the field set is tested natively.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use uuid::Uuid;

pub mod decorators;

/// A log level. `Debug` is off unless an environment turns it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub const fn as_str(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }

    /// Reads the `LOG_LEVEL` setting; anything unknown is `info`.
    pub fn parse(text: &str) -> Level {
        match text.trim().to_ascii_lowercase().as_str() {
            "debug" => Level::Debug,
            "warn" => Level::Warn,
            "error" => Level::Error,
            _ => Level::Info,
        }
    }
}

/// The kind of entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Request,
    Job,
    Send,
    PushSkip,
    PushOpen,
    DbWait,
    Error,
    /// A business step inside a request, at debug level (FR-029).
    Step,
    /// What a refused request held (FR-040): the one entry with text from the request.
    Invalid,
    /// A real-time domain event emitted on a successful request (feature 062).
    Biz,
}

impl Kind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Request => "request",
            Kind::Job => "job",
            Kind::Send => "send",
            Kind::PushSkip => "push_skip",
            Kind::PushOpen => "push_open",
            Kind::DbWait => "db_wait",
            Kind::Error => "error",
            Kind::Step => "step",
            Kind::Invalid => "invalid",
            Kind::Biz => "biz",
        }
    }
}

/// Closed-enum domain events emitted as `ev=biz` entries (feature 062).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BizEvent {
    RegisterSubmitted,
    RegisterSynced,
    CheckInScanned,
    TeacherAbsenceReported,
    CoverDecided,
    ExtraSessionCreated,
    SessionCancelled,
    NoticePublished,
    NoticeAcknowledged,
    ConversationPosted,
    BehaviourNoteCreated,
    ActivityPublished,
    ActivityAnswered,
    SuggestionSubmitted,
    SuggestionDecided,
    PresenceRequested,
    PresenceAnswered,
    PresenceEscalated,
    PupilAbsenceAnnounced,
    StudentEnrolled,
    ImportApplied,
    InvitationSent,
    InvitationAccepted,
    ProgressRecorded,
    VoiceLessonStarted,
    VoiceLessonClosed,
    PaymentRecorded,
    PaymentReversed,
    ReceiptIssued,
    PaperSheetEntered,
    OperatorAccessOpened,
    OperatorAccessEnded,
    PdfPrinted,
    McpToolCalled,
}

impl BizEvent {
    pub const fn as_str(self) -> &'static str {
        match self {
            BizEvent::RegisterSubmitted => "register_submitted",
            BizEvent::RegisterSynced => "register_synced",
            BizEvent::CheckInScanned => "check_in_scanned",
            BizEvent::TeacherAbsenceReported => "teacher_absence_reported",
            BizEvent::CoverDecided => "cover_decided",
            BizEvent::ExtraSessionCreated => "extra_session_created",
            BizEvent::SessionCancelled => "session_cancelled",
            BizEvent::NoticePublished => "notice_published",
            BizEvent::NoticeAcknowledged => "notice_acknowledged",
            BizEvent::ConversationPosted => "conversation_posted",
            BizEvent::BehaviourNoteCreated => "behaviour_note_created",
            BizEvent::ActivityPublished => "activity_published",
            BizEvent::ActivityAnswered => "activity_answered",
            BizEvent::SuggestionSubmitted => "suggestion_submitted",
            BizEvent::SuggestionDecided => "suggestion_decided",
            BizEvent::PresenceRequested => "presence_requested",
            BizEvent::PresenceAnswered => "presence_answered",
            BizEvent::PresenceEscalated => "presence_escalated",
            BizEvent::PupilAbsenceAnnounced => "pupil_absence_announced",
            BizEvent::StudentEnrolled => "student_enrolled",
            BizEvent::ImportApplied => "import_applied",
            BizEvent::InvitationSent => "invitation_sent",
            BizEvent::InvitationAccepted => "invitation_accepted",
            BizEvent::ProgressRecorded => "progress_recorded",
            BizEvent::VoiceLessonStarted => "voice_lesson_started",
            BizEvent::VoiceLessonClosed => "voice_lesson_closed",
            BizEvent::PaymentRecorded => "payment_recorded",
            BizEvent::PaymentReversed => "payment_reversed",
            BizEvent::ReceiptIssued => "receipt_issued",
            BizEvent::PaperSheetEntered => "paper_sheet_entered",
            BizEvent::OperatorAccessOpened => "operator_access_opened",
            BizEvent::OperatorAccessEnded => "operator_access_ended",
            BizEvent::PdfPrinted => "pdf_printed",
            BizEvent::McpToolCalled => "mcp_tool_called",
        }
    }
}

/// Entry surface for an `ev=biz` event (feature 062).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BizSurface {
    Web,
    Api,
    Mcp,
    System,
}

impl BizSurface {
    pub const fn as_str(self) -> &'static str {
        match self {
            BizSurface::Web => "web",
            BizSurface::Api => "api",
            BizSurface::Mcp => "mcp",
            BizSurface::System => "system",
        }
    }

    pub fn of_path(path: &str) -> BizSurface {
        if path == "/mcp" || path.starts_with("/mcp/") {
            BizSurface::Mcp
        } else if crate::http::Surface::of_path(path) == crate::http::Surface::Api {
            BizSurface::Api
        } else {
            BizSurface::Web
        }
    }
}

/// Optional closed-enum qualifier for an `ev=biz` event (feature 062).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BizMode {
    Online,
    Offline,
    Qr,
    Paper,
    Urgent,
    Routine,
    Group,
    Direct,
    Praise,
    Concern,
    Incident,
    Payment,
    Reversal,
    Refund,
    Read,
    Act,
    Manual,
    Auto,
}

impl BizMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            BizMode::Online => "online",
            BizMode::Offline => "offline",
            BizMode::Qr => "qr",
            BizMode::Paper => "paper",
            BizMode::Urgent => "urgent",
            BizMode::Routine => "routine",
            BizMode::Group => "group",
            BizMode::Direct => "direct",
            BizMode::Praise => "praise",
            BizMode::Concern => "concern",
            BizMode::Incident => "incident",
            BizMode::Payment => "payment",
            BizMode::Reversal => "reversal",
            BizMode::Refund => "refund",
            BizMode::Read => "read",
            BizMode::Act => "act",
            BizMode::Manual => "manual",
            BizMode::Auto => "auto",
        }
    }
}

/// A recorded business event queued in the request's [`Counters`] until the response succeeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BizRecord {
    pub event: BizEvent,
    pub mode: Option<BizMode>,
    pub count: u64,
}

/// How a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Refused,
    Invalid,
    Failed,
    TimedOut,
}

impl Outcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Refused => "refused",
            Outcome::Invalid => "invalid",
            Outcome::Failed => "failed",
            Outcome::TimedOut => "timed_out",
        }
    }

    /// The class of a response: by status, with the refusal and invalid-input codes told apart.
    pub fn of_status(status: u16, timed_out: bool) -> Outcome {
        match status {
            _ if timed_out => Outcome::TimedOut,
            408 | 504 => Outcome::TimedOut,
            401 | 403 | 404 | 423 | 429 => Outcome::Refused,
            400 | 409 | 410 | 413 | 415 | 422 => Outcome::Invalid,
            s if s >= 500 => Outcome::Failed,
            _ => Outcome::Ok,
        }
    }
}

/// What kind of failure an `error`, `job` or `send` entry stands for. Never the failure's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorClass {
    BindingMissing,
    Database,
    Timeout,
    Transport,
    ProviderRefused,
    DestinationExpired,
    Quota,
    Unreadable,
    Internal,
}

impl ErrorClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            ErrorClass::BindingMissing => "binding_missing",
            ErrorClass::Database => "database",
            ErrorClass::Timeout => "timeout",
            ErrorClass::Transport => "transport",
            ErrorClass::ProviderRefused => "provider_refused",
            ErrorClass::DestinationExpired => "destination_expired",
            ErrorClass::Quota => "quota",
            ErrorClass::Unreadable => "unreadable",
            ErrorClass::Internal => "internal",
        }
    }
}

/// How a background job step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOutcome {
    Done,
    Retry,
    GaveUp,
    Failed,
}

impl JobOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            JobOutcome::Done => "done",
            JobOutcome::Retry => "retry",
            JobOutcome::GaveUp => "gave_up",
            JobOutcome::Failed => "failed",
        }
    }
}

/// How an outbound send ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    Sent,
    Retry,
    Refused,
    Failed,
}

impl SendOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            SendOutcome::Sent => "sent",
            SendOutcome::Retry => "retry",
            SendOutcome::Refused => "refused",
            SendOutcome::Failed => "failed",
        }
    }
}

/// The channel of an outbound send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Email,
    WebPush,
    Fcm,
    Apns,
    /// The demo build's own destination (nothing leaves the product).
    Demo,
}

impl Channel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Channel::Email => "email",
            Channel::WebPush => "web_push",
            Channel::Fcm => "fcm",
            Channel::Apns => "apns",
            Channel::Demo => "demo",
        }
    }
}

/// The deployment, from the `ENVIRONMENT` setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Production,
    Staging,
    Demo,
    Dev,
}

impl Environment {
    pub const fn as_str(self) -> &'static str {
        match self {
            Environment::Production => "production",
            Environment::Staging => "staging",
            Environment::Demo => "demo",
            Environment::Dev => "dev",
        }
    }

    pub fn parse(text: &str) -> Environment {
        match text.trim().to_ascii_lowercase().as_str() {
            "production" => Environment::Production,
            "staging" => Environment::Staging,
            "demo" => Environment::Demo,
            _ => Environment::Dev,
        }
    }
}

/// A matched route template such as `/s/{slug}/{role}/suggestions/{id}`. It is built only from the
/// router's own match, never from the raw path, so it holds no identifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteTemplate(String);

impl RouteTemplate {
    pub fn matched(template: &str) -> RouteTemplate {
        RouteTemplate(template.to_owned())
    }

    pub fn unmatched() -> RouteTemplate {
        RouteTemplate("unmatched".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A Postgres SQLSTATE: exactly five characters of `0-9A-Z`. It is a code from a fixed list, never
/// text the database wrote, so it can name no person and no value (feature 032 FR-025).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SqlState([u8; 5]);

impl SqlState {
    pub fn parse(bytes: &[u8]) -> Option<SqlState> {
        let code: [u8; 5] = bytes.try_into().ok()?;
        code.iter().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase()).then_some(SqlState(code))
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("?????")
    }
}

/// How a database failure showed itself (feature 032 FR-025). A fixed list, so a fault name can
/// carry no data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Postgres answered with an error; the SQLSTATE says which.
    ServerError,
    /// The other end closed the connection while an operation was outstanding.
    PeerClosed,
    SocketRead,
    SocketWrite,
    /// The connection task ended with an error.
    ConnectionLost,
    /// The connection could not be opened.
    Connect,
}

impl Fault {
    pub const fn as_str(self) -> &'static str {
        match self {
            Fault::ServerError => "server_error",
            Fault::PeerClosed => "peer_closed",
            Fault::SocketRead => "socket_read",
            Fault::SocketWrite => "socket_write",
            Fault::ConnectionLost => "connection_lost",
            Fault::Connect => "connect",
        }
    }
}

/// Where in Postgres' own source an error was raised, from the `F`, `L` and `R` fields of its error
/// response: `elog.c:1234:routine_name`. These name code, never data, so they are safe to log and
/// tell a "system_error" apart from another. Anything outside `[A-Za-z0-9_.]` is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PgSource(String);

impl PgSource {
    pub fn parse(file: &[u8], line: Option<&[u8]>, routine: &[u8]) -> Option<PgSource> {
        let word = |b: &[u8], max: usize| {
            !b.is_empty() && b.len() <= max && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'.')
        };
        if !word(file, 48) || !word(routine, 64) {
            return None;
        }
        let line = line.filter(|l| l.len() <= 6 && l.iter().all(u8::is_ascii_digit)).unwrap_or(b"0");
        Some(PgSource(format!(
            "{}:{}:{}",
            std::str::from_utf8(file).ok()?,
            std::str::from_utf8(line).ok()?,
            std::str::from_utf8(routine).ok()?
        )))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The evidence of a database failure: its fault and, for a server error, its SQLSTATE and the place
/// in Postgres' source that raised it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DbFailure {
    pub fault: Fault,
    pub sqlstate: Option<SqlState>,
    pub source: Option<PgSource>,
    /// The whole error response as `code=value` pairs (`M`, `D`, `H`, `W` and the rest), cut to 1 KiB.
    /// TEMPORARY (FR-033): it can quote data; remove once the unexplained 503s are understood.
    pub text: Option<String>,
}

/// A refusal's reason, placed on the response by the code that refused. `check` is the policy
/// action name when a policy decision refused; `reason` is a fixed word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub check: Option<&'static str>,
    pub reason: &'static str,
}

/// One log entry. Private fields: the only way in is a typed method.
#[derive(Clone, Debug)]
pub struct Entry {
    level: Level,
    kind: Kind,
    fields: BTreeMap<&'static str, Value>,
}

impl Entry {
    pub fn new(level: Level, kind: Kind) -> Entry {
        Entry {
            level,
            kind,
            fields: BTreeMap::new(),
        }
    }

    pub fn request(request_id: Uuid) -> Entry {
        Entry::new(Level::Info, Kind::Request).uuid("req", request_id)
    }

    pub fn job(job: &'static str) -> Entry {
        Entry::new(Level::Info, Kind::Job).text("job", job)
    }

    pub fn send(channel: Channel) -> Entry {
        Entry::new(Level::Info, Kind::Send).text("channel", channel.as_str())
    }

    /// A real-time domain event (feature 062): closed-enum fields and integer counts only.
    pub fn biz(event: BizEvent) -> Entry {
        Entry::new(Level::Info, Kind::Biz).text("event", event.as_str())
    }

    pub fn biz_role(self, role: &'static str) -> Entry {
        self.text("role", role)
    }

    pub fn biz_surface(self, surface: BizSurface) -> Entry {
        self.text("surface", surface.as_str())
    }

    pub fn biz_mode(self, mode: BizMode) -> Entry {
        self.text("mode", mode.as_str())
    }

    pub fn count(self, count: u64) -> Entry {
        self.number("count", count.max(1))
    }

    /// The detail of a 422 (FR-040), filled with [`Entry::detail`] by `invalid_log` alone.
    pub fn invalid(request_id: Uuid) -> Entry {
        Entry::new(Level::Warn, Kind::Invalid).uuid("req", request_id)
    }

    pub(crate) fn detail(mut self, key: &'static str, value: Value) -> Entry {
        self.fields.insert(key, value);
        self
    }

    /// A business step of one request (FR-029): off unless the level is debug.
    pub fn step(request_id: Uuid, name: &'static str) -> Entry {
        Entry::new(Level::Debug, Kind::Step)
            .uuid("req", request_id)
            .text("step", name)
    }

    /// A policy decision (FR-030): the action, `allow` or `deny`, the deny reason, and how many times
    /// the request asked the same question.
    pub fn access(self, step: &AccessStep) -> Entry {
        let entry = self
            .text("check", step.check)
            .text("decision", if step.allow { "allow" } else { "deny" });
        let entry = if step.allow { entry } else { entry.text("deny", step.reason) };
        entry.repeated(step.n)
    }

    /// Data a request changed (FR-031): verb and table from the statement template, statements run
    /// and rows the database reported. Never a row, a value or an identifier.
    pub fn write(self, op: &'static str, table: &'static str, statements: u32, rows: u64) -> Entry {
        self.text("op", op)
            .text("table", table)
            .number("stmts", u64::from(statements))
            .number("rows", rows)
    }

    pub fn error(class: ErrorClass) -> Entry {
        Entry::new(Level::Error, Kind::Error).text("class", class.as_str())
    }

    /// A push dispatch skipped before or after calling the provider (032 FR-045).
    pub fn push_skip(school: Uuid) -> Entry {
        Entry::new(Level::Info, Kind::PushSkip).school(school)
    }

    /// A push tap resolved via `/api/v1/inbox/links/{locator}` or `/inbox/open/{locator}` (032 FR-046).
    pub fn push_open(req: Uuid, school: Uuid) -> Entry {
        Entry::new(Level::Info, Kind::PushOpen).req(req).school(school)
    }

    pub fn level(mut self, level: Level) -> Entry {
        self.level = level;
        self
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn get_level(&self) -> Level {
        self.level
    }

    fn uuid(mut self, key: &'static str, id: Uuid) -> Entry {
        self.fields.insert(key, Value::String(id.to_string()));
        self
    }

    // Only `&'static str` values: a static string cannot be built from request data.
    fn text(mut self, key: &'static str, value: &'static str) -> Entry {
        self.fields.insert(key, Value::String(value.to_owned()));
        self
    }

    fn number(mut self, key: &'static str, value: u64) -> Entry {
        self.fields.insert(key, Value::from(value));
        self
    }

    pub fn req(self, id: Uuid) -> Entry {
        self.uuid("req", id)
    }

    pub fn client_req(self, id: Uuid) -> Entry {
        self.uuid("creq", id)
    }

    pub fn school(self, id: Uuid) -> Entry {
        self.uuid("school", id)
    }

    pub fn maybe_school(self, id: Option<Uuid>) -> Entry {
        match id {
            Some(id) => self.school(id),
            None => self,
        }
    }

    pub fn surface_web(self, web: bool) -> Entry {
        self.text("surface", if web { "web" } else { "api" })
    }

    pub fn method(self, method: &str) -> Entry {
        // A method outside the standard set is logged as `OTHER`, so a crafted verb is not echoed.
        let known = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
        let name = known
            .iter()
            .find(|m| m.eq_ignore_ascii_case(method))
            .copied()
            .unwrap_or("OTHER");
        self.text("method", name)
    }

    pub fn route(mut self, route: &RouteTemplate) -> Entry {
        self.fields
            .insert("route", Value::String(route.as_str().to_owned()));
        self
    }

    pub fn status(self, status: u16) -> Entry {
        self.number("status", u64::from(status))
    }

    pub fn provider_status(self, status: u16) -> Entry {
        self.number("provider_status", u64::from(status))
    }

    pub fn ms(self, ms: u64) -> Entry {
        self.number("ms", ms)
    }

    pub fn db(self, statements: u32, wait_ms: u64) -> Entry {
        self.number("db_q", u64::from(statements))
            .number("db_ms", wait_ms)
    }

    pub fn subrequests(self, count: u32) -> Entry {
        self.number("sub", u64::from(count))
    }

    pub fn outcome(self, outcome: Outcome) -> Entry {
        self.text("outcome", outcome.as_str())
    }

    pub fn job_outcome(self, outcome: JobOutcome) -> Entry {
        self.text("outcome", outcome.as_str())
    }

    pub fn send_outcome(self, outcome: SendOutcome) -> Entry {
        self.text("outcome", outcome.as_str())
    }

    pub fn class(self, class: ErrorClass) -> Entry {
        self.text("class", class.as_str())
    }

    pub fn attempt(self, attempt: u32) -> Entry {
        self.number("attempt", u64::from(attempt))
    }

    pub fn dispatch(self, id: Uuid) -> Entry {
        self.uuid("dispatch_id", id)
    }

    /// Validates against `domain::notifications::Category::ALL`; unknown strings are dropped.
    pub fn category(self, code: &str) -> Entry {
        match domain::notifications::Category::ALL.iter().find(|c| c.code() == code) {
            Some(c) => self.text("category", c.code()),
            None => self,
        }
    }

    /// Validates against `domain::notifications::Event::ALL`; unknown strings are dropped.
    pub fn event(self, code: Option<&str>) -> Entry {
        let Some(code) = code else { return self };
        match domain::notifications::Event::ALL.iter().find(|e| e.code() == code) {
            Some(e) => self.text("event", e.code()),
            None => self,
        }
    }

    /// Validates via `domain::Role::parse`; unknown strings are dropped.
    pub fn role(self, role: &str) -> Entry {
        match domain::Role::parse(role) {
            Some(r) => self.text("role", r.as_str()),
            None => self,
        }
    }

    pub fn channel_code(self, code: &str) -> Entry {
        let name = match code {
            "fcm" => "fcm",
            "apns" => "apns",
            "web_push" => "web_push",
            "demo" => "demo",
            "email" => "email",
            _ => "unknown",
        };
        self.text("channel", name)
    }

    pub fn reason(self, reason: &'static str) -> Entry {
        self.text("reason", reason)
    }

    pub fn resolve_outcome(self, outcome: &'static str) -> Entry {
        self.text("resolve_outcome", outcome)
    }

    pub fn first_open(mut self, first: bool) -> Entry {
        self.fields.insert("first_open", Value::Bool(first));
        self
    }

    pub fn provider_ms(self, ms: u64) -> Entry {
        self.number("provider_ms", ms)
    }

    pub fn lag_ms(self, ms: u64) -> Entry {
        self.number("lag_ms", ms)
    }

    pub fn time_to_open_ms(self, ms: u64) -> Entry {
        self.number("time_to_open_ms", ms)
    }

    /// A fixed name for the thing a failure or step concerns (`timetable_queue`, `services`, a phase).
    pub fn what(self, name: &'static str) -> Entry {
        self.text("what", name)
    }

    pub fn problem_code(self, code: &'static str) -> Entry {
        self.text("code", code)
    }

    /// The evidence of a database failure (FR-025): `fault`, and `sqlstate` when Postgres gave one.
    pub fn db_failure(mut self, failure: Option<DbFailure>) -> Entry {
        if let Some(failure) = failure {
            self.fields.insert("fault", Value::String(failure.fault.as_str().to_owned()));
            if let Some(code) = failure.sqlstate {
                self.fields.insert("sqlstate", Value::String(code.as_str().to_owned()));
            }
            if let Some(text) = failure.text {
                self.fields.insert("pgerr", Value::String(text));
            }
            if let Some(source) = failure.source {
                self.fields.insert("pgsrc", Value::String(source.as_str().to_owned()));
            }
        }
        self
    }

    pub fn refusal(self, refusal: Refusal) -> Entry {
        let entry = self.text("deny", refusal.reason);
        match refusal.check {
            Some(check) => entry.text("check", check),
            None => entry,
        }
    }

    /// A database operation outstanding at a deadline: a fixed operation name, its elapsed time and
    /// the hexadecimal FNV-1a of its statement template (never the statement).
    pub fn operation(self, name: &'static str, ms: u64, fingerprint: u64) -> Entry {
        self.text("operation", name)
            .number("operation_ms", ms)
            .fingerprint(fingerprint)
    }

    fn fingerprint(mut self, fingerprint: u64) -> Entry {
        self.fields
            .insert("fingerprint", Value::String(format!("{fingerprint:016x}")));
        self
    }

    /// `n`: how many identical entries this one stands for.
    fn repeated(self, n: u32) -> Entry {
        if n > 1 {
            self.number("n", u64::from(n))
        } else {
            self
        }
    }

    fn signature(&self) -> String {
        let mut signature = format!("{}|{}", self.kind.as_str(), self.level.as_str());
        for (key, value) in &self.fields {
            if *key != "req" && *key != "creq" {
                signature.push_str(&format!("|{key}={value}"));
            }
        }
        signature
    }

    fn render(&self, common: &Common) -> String {
        let mut map = Map::new();
        map.insert("ev".into(), Value::from(self.kind.as_str()));
        map.insert("lvl".into(), Value::from(self.level.as_str()));
        map.insert("env".into(), Value::from(common.environment.as_str()));
        map.insert("rev".into(), Value::from(common.revision.as_str()));
        for (key, value) in &self.fields {
            map.insert((*key).to_owned(), value.clone());
        }
        Value::Object(map).to_string()
    }
}

/// The one summary line of a request (feature 032 FR-001), built from the response the router
/// produced and the facts the handlers left. `response` is `None` when the Worker itself failed.
/// The Worker adapter calls it; so do the native tests, against the real router.
#[allow(clippy::too_many_arguments)]
pub fn request_summary<B>(
    id: Uuid,
    facts: &RequestFacts,
    db: (u32, u64),
    subrequests: u32,
    method: &str,
    path: &str,
    response: Option<&axum::http::Response<B>>,
    elapsed_ms: u64,
    timed_out: bool,
) -> Entry {
    request_summary_denied(id, facts, db, subrequests, method, path, response, elapsed_ms, timed_out, None)
}

/// [`request_summary`] plus the first policy deny the request recorded with [`decided`].
#[allow(clippy::too_many_arguments)]
pub fn request_summary_denied<B>(
    id: Uuid,
    facts: &RequestFacts,
    db: (u32, u64),
    subrequests: u32,
    method: &str,
    path: &str,
    response: Option<&axum::http::Response<B>>,
    elapsed_ms: u64,
    timed_out: bool,
    denied: Option<Refusal>,
) -> Entry {
    let entry = Entry::request(id)
        .maybe_school(facts.school())
        .surface_web(crate::http::Surface::of_path(path) == crate::http::Surface::Web)
        .method(method)
        .ms(elapsed_ms)
        .db(db.0, db.1)
        .subrequests(subrequests);
    let entry = match facts.client_request() {
        Some(client) => entry.client_req(client),
        None => entry,
    };
    let Some(response) = response else {
        return entry
            .route(&facts.route().unwrap_or_else(RouteTemplate::unmatched))
            .status(500)
            .outcome(Outcome::Failed);
    };
    let status = response.status().as_u16();
    let route = response
        .extensions()
        .get::<RouteTemplate>()
        .cloned()
        .or_else(|| facts.route())
        .unwrap_or_else(RouteTemplate::unmatched);
    let mut entry = entry
        .route(&route)
        .status(status)
        .outcome(Outcome::of_status(status, timed_out));
    if let Some(code) = response.extensions().get::<crate::http::LoggedCode>() {
        entry = entry.problem_code(code.0);
    }
    match response.extensions().get::<Refusal>() {
        Some(refusal) => entry.refusal(*refusal),
        None if matches!(status, 403 | 404) => match denied {
            Some(refusal) => entry.refusal(refusal),
            None => entry,
        },
        None => entry,
    }
}

/// Builds `ev=biz` entries enriched with the request's verified school, actor role, and surface.
pub fn biz_entries(
    request_id: Uuid,
    facts: &RequestFacts,
    path: &str,
    records: &[BizRecord],
) -> Vec<Entry> {
    let school = facts.school();
    let role = facts.actor().map(|(_, _, r)| r);
    let surface = BizSurface::of_path(path);
    records
        .iter()
        .map(|record| {
            let mut entry = Entry::biz(record.event)
                .req(request_id)
                .maybe_school(school)
                .biz_surface(surface)
                .count(record.count);
            if let Some(role) = role {
                entry = entry.biz_role(role);
            }
            if let Some(mode) = record.mode {
                entry = entry.biz_mode(mode);
            }
            entry
        })
        .collect()
}

/// Where lines go. The Worker's sink calls the console; the demo's keeps a ring; tests collect.
pub trait LogSink: Send + Sync {
    fn write(&self, level: Level, line: &str);
}

struct Common {
    environment: Environment,
    revision: String,
}

/// The logger handlers and the Worker adapter use: a sink, a minimum level and the two fixed values
/// every line carries.
#[derive(Clone)]
pub struct Logger {
    sink: Arc<dyn LogSink>,
    min: Level,
    common: Arc<Common>,
    clock: fn() -> u64,
}

impl Logger {
    /// `revision` is kept only when it is a short hexadecimal commit; anything else becomes `unknown`.
    pub fn new(
        sink: Arc<dyn LogSink>,
        min: Level,
        environment: Environment,
        revision: &str,
    ) -> Logger {
        let revision = revision.trim();
        let valid = !revision.is_empty()
            && revision.len() <= 40
            && revision.bytes().all(|b| b.is_ascii_hexdigit());
        Logger {
            sink,
            min,
            clock: || 0,
            common: Arc::new(Common {
                environment,
                revision: if valid {
                    revision.to_ascii_lowercase()
                } else {
                    "unknown".to_owned()
                },
            }),
        }
    }

    /// The clock handlers use to time their own work (the Worker has no `Instant`); zero until set.
    pub fn with_clock(mut self, clock: fn() -> u64) -> Logger {
        self.clock = clock;
        self
    }

    pub fn now_ms(&self) -> u64 {
        (self.clock)()
    }

    /// Whether an entry at `level` would be written; callers skip building steps when it would not.
    pub fn enabled(&self, level: Level) -> bool {
        level >= self.min
    }

    pub fn emit(&self, entry: &Entry) {
        if entry.level >= self.min {
            let line = entry.render(&self.common);
            // A sink that panics must never change the response (FR-007).
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.sink.write(entry.level, &line)
            }));
        }
    }

    /// Writes collapsed entries, each with `n` when it stands for more than one.
    pub fn emit_all(&self, collapse: Collapse) {
        for entry in collapse.finish() {
            self.emit(&entry);
        }
    }
}

/// Collects entries and merges the ones that are identical apart from their request ids.
#[derive(Default)]
pub struct Collapse {
    order: Vec<String>,
    seen: BTreeMap<String, (Entry, u32)>,
}

impl Collapse {
    pub fn push(&mut self, entry: Entry) {
        let signature = entry.signature();
        match self.seen.get_mut(&signature) {
            Some((_, n)) => *n += 1,
            None => {
                self.order.push(signature.clone());
                self.seen.insert(signature, (entry, 1));
            }
        }
    }

    pub fn finish(mut self) -> Vec<Entry> {
        self.order
            .into_iter()
            .filter_map(|signature| self.seen.remove(&signature))
            .map(|(entry, n)| entry.repeated(n))
            .collect()
    }
}

/// Counters the Worker adapter fills during one request. Cloned handles share the same counts.
#[derive(Clone, Debug, Default)]
pub struct Counters(Arc<CounterCells>);

#[derive(Debug, Default)]
struct CounterCells {
    statements: AtomicU32,
    db_wait_ms: AtomicU64,
    subrequests: AtomicU32,
    denied: Mutex<Option<Refusal>>,
    access: Mutex<Vec<AccessStep>>,
    biz: Mutex<Vec<BizRecord>>,
}

/// How many distinct policy questions one request records; further ones are not counted.
const ACCESS_STEPS_PER_REQUEST: usize = 32;

/// Maximum `ev=biz` entries kept per request (feature 062 FR-003).
const BIZ_EVENTS_PER_REQUEST: usize = 32;

/// One policy question a request asked and the answer it got (FR-030).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessStep {
    pub check: &'static str,
    pub allow: bool,
    pub reason: &'static str,
    pub n: u32,
}

impl Counters {
    pub fn statement(&self) {
        self.0.statements.fetch_add(1, Ordering::Relaxed);
    }

    pub fn db_wait(&self, ms: u64) {
        self.0.db_wait_ms.fetch_add(ms, Ordering::Relaxed);
    }

    pub fn subrequest(&self) {
        self.0.subrequests.fetch_add(1, Ordering::Relaxed);
    }

    pub fn statements(&self) -> u32 {
        self.0.statements.load(Ordering::Relaxed)
    }

    pub fn db_wait_ms(&self) -> u64 {
        self.0.db_wait_ms.load(Ordering::Relaxed)
    }

    pub fn subrequests(&self) -> u32 {
        self.0.subrequests.load(Ordering::Relaxed)
    }

    /// The first policy deny of the request, if any (see [`decided`]).
    pub fn denied(&self) -> Option<Refusal> {
        self.0.denied.lock().ok().and_then(|d| *d)
    }

    /// Every distinct policy question of the request and its answer, in first-asked order (FR-030).
    pub fn access_steps(&self) -> Vec<AccessStep> {
        self.0.access.lock().map(|a| a.clone()).unwrap_or_default()
    }

    /// Recorded real-time domain events for this request (feature 062).
    pub fn biz_events(&self) -> Vec<BizRecord> {
        self.0.biz.lock().map(|b| b.clone()).unwrap_or_default()
    }

    fn record_biz(&self, event: BizEvent, mode: Option<BizMode>, count: u64) {
        if let Ok(mut events) = self.0.biz.lock()
            && events.len() < BIZ_EVENTS_PER_REQUEST
        {
            events.push(BizRecord { event, mode, count: count.max(1) });
        }
    }

    fn access(&self, check: &'static str, allow: bool, reason: &'static str) {
        if let Ok(mut steps) = self.0.access.lock() {
            if let Some(step) = steps
                .iter_mut()
                .find(|s| s.check == check && s.allow == allow && s.reason == reason)
            {
                step.n = step.n.saturating_add(1);
            } else if steps.len() < ACCESS_STEPS_PER_REQUEST {
                steps.push(AccessStep { check, allow, reason, n: 1 });
            }
        }
    }

    fn deny(&self, refusal: Refusal) {
        if let Ok(mut slot) = self.0.denied.lock() {
            slot.get_or_insert(refusal);
        }
    }
}

/// Passes a policy decision through and, when it denies, remembers the action and the reason for the
/// request's summary line (FR-003). Best effort: the summary attaches it only to a 403 or 404 that no
/// handler explained itself, and it is the first deny of the request.
pub fn decided(action: domain::Action, decision: domain::Decision) -> domain::Decision {
    let name = intern(format!("{action:?}").split(['(', ' ', '{']).next().unwrap_or("unknown"));
    if decision == domain::Decision::Allow {
        CURRENT.with(|c| {
            if let Some(counters) = c.borrow().as_ref() {
                counters.access(name, true, "");
            }
        });
    }
    if let domain::Decision::Deny(reason) = decision {
        let reason = match reason {
            domain::DenyReason::OtherSchool => "other_school",
            domain::DenyReason::RoleNotAllowed => "role_not_allowed",
            domain::DenyReason::MissingGrant(_) => "missing_grant",
            domain::DenyReason::NoRelationship => "no_relationship",
            domain::DenyReason::WrongResource => "wrong_resource",
        };
        CURRENT.with(|c| {
            if let Some(counters) = c.borrow().as_ref() {
                counters.access(name, false, reason);
                counters.deny(Refusal { check: Some(name), reason });
            }
        });
    }
    decision
}

/// A variant name as a `&'static str`. The set of policy actions is fixed, so the table stays small.
fn intern(name: &str) -> &'static str {
    thread_local! {
        static NAMES: std::cell::RefCell<BTreeMap<String, &'static str>> = const { std::cell::RefCell::new(BTreeMap::new()) };
    }
    NAMES.with(|names| {
        *names
            .borrow_mut()
            .entry(name.to_owned())
            .or_insert_with(|| Box::leak(name.to_owned().into_boxed_str()))
    })
}

thread_local! {
    static CURRENT: std::cell::RefCell<Option<Counters>> = const { std::cell::RefCell::new(None) };
}

/// Runs a future with `counters` as the current request's counters on every poll, so an adapter can
/// call [`subrequest`] without being handed anything. A Workers isolate interleaves requests on one
/// thread; setting the value during each poll keeps each request's count its own (the same device
/// as the CSP nonce in `http`).
pub struct WithCounters<F> {
    counters: Counters,
    inner: std::pin::Pin<Box<F>>,
}

impl<F> WithCounters<F> {
    pub fn new(counters: Counters, inner: F) -> WithCounters<F> {
        WithCounters {
            counters,
            inner: Box::pin(inner),
        }
    }
}

impl<F: std::future::Future> std::future::Future for WithCounters<F> {
    type Output = F::Output;

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<F::Output> {
        let this = &mut *self;
        let previous = CURRENT.with(|c| c.replace(Some(this.counters.clone())));
        let out = this.inner.as_mut().poll(cx);
        CURRENT.with(|c| *c.borrow_mut() = previous);
        out
    }
}

/// Counts one subrequest (outbound HTTP, queue send, Durable Object call) for the request being
/// handled. Outside a request it does nothing.
pub fn subrequest() {
    CURRENT.with(|c| {
        if let Some(counters) = c.borrow().as_ref() {
            counters.subrequest();
        }
    });
}

/// Records one domain event for the current request (feature 062). Emitted only when the request
/// returns a 2xx or 3xx status. Outside a request it does nothing.
pub fn biz(event: BizEvent, mode: Option<BizMode>, count: u64) {
    CURRENT.with(|c| {
        if let Some(counters) = c.borrow().as_ref() {
            counters.record_biz(event, mode, count);
        }
    });
}

/// What the request's code tells the Worker about itself: the school (from the request context
/// only) and the client's request id. Shared with the adapter through a request extension.
#[derive(Clone, Debug, Default)]
pub struct RequestFacts(Arc<Mutex<Facts>>);

#[derive(Debug, Default)]
struct Facts {
    school: Option<Uuid>,
    client_request: Option<Uuid>,
    route: Option<RouteTemplate>,
    /// Person, membership and role of the signed-in actor, for the `invalid` entry only.
    actor: Option<(Uuid, Uuid, &'static str)>,
    /// Account and email of the actor, for the browser reporter only (FR-042). Never logged here.
    account: Option<(Uuid, String)>,
}

impl RequestFacts {
    pub fn set_school(&self, school: Uuid) {
        if let Ok(mut facts) = self.0.lock() {
            facts.school = Some(school);
        }
    }

    pub fn set_actor(&self, person: Uuid, membership: Uuid, role: &'static str) {
        if let Ok(mut facts) = self.0.lock() {
            facts.actor = Some((person, membership, role));
        }
    }

    pub fn actor(&self) -> Option<(Uuid, Uuid, &'static str)> {
        self.0.lock().ok().and_then(|facts| facts.actor)
    }

    pub fn set_account(&self, account: Uuid, email: &str) {
        if let Ok(mut facts) = self.0.lock() {
            facts.account = Some((account, email.to_owned()));
        }
    }

    pub fn account(&self) -> Option<(Uuid, String)> {
        self.0.lock().ok().and_then(|facts| facts.account.clone())
    }

    pub fn set_client_request(&self, id: Uuid) {
        if let Ok(mut facts) = self.0.lock() {
            facts.client_request = Some(id);
        }
    }

    /// The matched route, kept here so the summary still names it when the Worker replaces the
    /// router's response with a timeout or database-unavailable one (FR-024).
    pub fn set_route(&self, route: RouteTemplate) {
        if let Ok(mut facts) = self.0.lock() {
            facts.route = Some(route);
        }
    }

    pub fn route(&self) -> Option<RouteTemplate> {
        self.0.lock().ok().and_then(|facts| facts.route.clone())
    }

    pub fn school(&self) -> Option<Uuid> {
        self.0.lock().ok().and_then(|facts| facts.school)
    }

    pub fn client_request(&self) -> Option<Uuid> {
        self.0.lock().ok().and_then(|facts| facts.client_request)
    }
}

/// Collects every line in memory. For tests and for the demo ring.
#[derive(Clone, Default)]
pub struct MemorySink {
    lines: Arc<Mutex<Vec<String>>>,
    limit: Option<usize>,
}

impl MemorySink {
    pub fn new() -> MemorySink {
        MemorySink::default()
    }

    /// A ring that keeps only the latest `limit` lines.
    pub fn ring(limit: usize) -> MemorySink {
        MemorySink {
            lines: Arc::default(),
            limit: Some(limit),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines
            .lock()
            .map(|lines| lines.clone())
            .unwrap_or_default()
    }
}

impl LogSink for MemorySink {
    fn write(&self, _level: Level, line: &str) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.push(line.to_owned());
            if let Some(limit) = self.limit
                && lines.len() > limit
            {
                lines.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logger(min: Level) -> (Logger, MemorySink) {
        let sink = MemorySink::new();
        (
            Logger::new(Arc::new(sink.clone()), min, Environment::Staging, "ABCDEF1"),
            sink,
        )
    }

    fn parse(line: &str) -> Map<String, Value> {
        serde_json::from_str::<Value>(line)
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn a_request_entry_has_exactly_the_contract_keys() {
        let (log, sink) = logger(Level::Info);
        let req = Uuid::from_u128(7);
        let route = RouteTemplate::matched("/s/{slug}/{role}/suggestions/{id}");
        log.emit(
            &Entry::request(req)
                .client_req(Uuid::from_u128(8))
                .school(Uuid::from_u128(9))
                .surface_web(true)
                .method("get")
                .route(&route)
                .status(403)
                .ms(12)
                .db(4, 3)
                .subrequests(1)
                .outcome(Outcome::Refused)
                .problem_code("forbidden")
                .refusal(Refusal {
                    check: Some("ViewChild"),
                    reason: "no_relationship",
                }),
        );
        let line = parse(&sink.lines()[0]);
        let mut keys: Vec<&str> = line.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "check", "code", "creq", "db_ms", "db_q", "deny", "env", "ev", "lvl", "method",
                "ms", "outcome", "req", "rev", "route", "school", "status", "sub", "surface"
            ]
        );
        assert_eq!(line["method"], "GET");
        assert_eq!(line["rev"], "abcdef1");
        assert_eq!(line["env"], "staging");
    }

    #[test]
    fn a_crafted_method_and_revision_are_not_echoed() {
        let (log, sink) = {
            let sink = MemorySink::new();
            (
                Logger::new(
                    Arc::new(sink.clone()),
                    Level::Info,
                    Environment::Dev,
                    "not a commit; secret",
                ),
                sink,
            )
        };
        log.emit(&Entry::request(Uuid::nil()).method("PRIVATE-NAME"));
        let line = parse(&sink.lines()[0]);
        assert_eq!(line["method"], "OTHER");
        assert_eq!(line["rev"], "unknown");
    }

    #[test]
    fn debug_is_dropped_at_info_and_kept_at_debug() {
        let (log, sink) = logger(Level::Info);
        log.emit(&Entry::job("x").level(Level::Debug));
        assert!(sink.lines().is_empty());
        let (log, sink) = logger(Level::Debug);
        log.emit(&Entry::job("x").level(Level::Debug));
        assert_eq!(sink.lines().len(), 1);
    }

    #[test]
    fn identical_entries_collapse_into_one_with_a_count() {
        let (log, sink) = logger(Level::Info);
        let mut collapse = Collapse::default();
        for n in 0..3 {
            collapse.push(Entry::error(ErrorClass::Database).req(Uuid::from_u128(n)));
        }
        collapse.push(Entry::error(ErrorClass::Timeout));
        log.emit_all(collapse);
        let lines = sink.lines();
        assert_eq!(lines.len(), 2);
        assert_eq!(parse(&lines[0])["n"], 3);
        assert!(!parse(&lines[1]).contains_key("n"));
    }

    #[test]
    fn outcome_classes_follow_the_status() {
        assert_eq!(Outcome::of_status(200, false), Outcome::Ok);
        assert_eq!(Outcome::of_status(303, false), Outcome::Ok);
        assert_eq!(Outcome::of_status(403, false), Outcome::Refused);
        assert_eq!(Outcome::of_status(404, false), Outcome::Refused);
        assert_eq!(Outcome::of_status(422, false), Outcome::Invalid);
        assert_eq!(Outcome::of_status(500, false), Outcome::Failed);
        assert_eq!(Outcome::of_status(200, true), Outcome::TimedOut);
    }

    #[test]
    fn a_ring_keeps_only_the_latest_lines() {
        let sink = MemorySink::ring(2);
        for n in 0..4 {
            sink.write(Level::Info, &n.to_string());
        }
        assert_eq!(sink.lines(), ["2", "3"]);
    }

    #[tokio::test]
    async fn subrequests_count_for_the_request_that_made_them() {
        let (one, two) = (Counters::default(), Counters::default());
        let a = WithCounters::new(one.clone(), async {
            subrequest();
            tokio::task::yield_now().await;
            subrequest();
        });
        let b = WithCounters::new(two.clone(), async {
            subrequest();
        });
        tokio::join!(a, b);
        subrequest(); // outside any request: ignored
        assert_eq!((one.subrequests(), two.subrequests()), (2, 1));
    }

    #[tokio::test]
    async fn the_first_policy_deny_of_a_request_is_remembered_with_its_action() {
        let counters = Counters::default();
        WithCounters::new(counters.clone(), async {
            let allowed = decided(domain::Action::ViewInbox, domain::Decision::Allow);
            assert_eq!(allowed, domain::Decision::Allow);
            decided(domain::Action::ViewInbox, domain::Decision::Deny(domain::DenyReason::RoleNotAllowed));
            decided(domain::Action::ViewRoster, domain::Decision::Deny(domain::DenyReason::OtherSchool));
        })
        .await;
        let denied = counters.denied().expect("a deny");
        assert_eq!((denied.check, denied.reason), (Some("ViewInbox"), "role_not_allowed"));
        assert!(Counters::default().denied().is_none());
    }

    #[test]
    fn counters_share_across_clones() {
        let counters = Counters::default();
        let clone = counters.clone();
        clone.statement();
        clone.statement();
        clone.subrequest();
        clone.db_wait(5);
        assert_eq!(
            (
                counters.statements(),
                counters.subrequests(),
                counters.db_wait_ms()
            ),
            (2, 1, 5)
        );
    }

    #[tokio::test]
    async fn biz_events_isolate_cap_and_enrich() {
        let (one, two) = (Counters::default(), Counters::default());
        let a = WithCounters::new(one.clone(), async {
            for _ in 0..40 {
                biz(BizEvent::RegisterSubmitted, Some(BizMode::Offline), 1);
            }
        });
        let b = WithCounters::new(two.clone(), async {
            biz(BizEvent::PaymentRecorded, Some(BizMode::Payment), 2);
        });
        tokio::join!(a, b);
        biz(BizEvent::PdfPrinted, None, 1); // outside any request: ignored
        assert_eq!(one.biz_events().len(), BIZ_EVENTS_PER_REQUEST);
        assert_eq!(two.biz_events().len(), 1);

        let facts = RequestFacts::default();
        facts.set_school(Uuid::from_u128(11));
        facts.set_actor(Uuid::from_u128(12), Uuid::from_u128(13), "finance_officer");
        let (log, sink) = logger(Level::Info);
        for entry in biz_entries(Uuid::from_u128(14), &facts, "/api/v1/m/x/tuition/payments", &two.biz_events()) {
            log.emit(&entry);
        }
        let line = parse(&sink.lines()[0]);
        assert_eq!(line["ev"], "biz");
        assert_eq!(line["lvl"], "info");
        assert_eq!(line["event"], "payment_recorded");
        assert_eq!(line["mode"], "payment");
        assert_eq!(line["surface"], "api");
        assert_eq!(line["role"], "finance_officer");
        assert_eq!(line["count"], 2);
        assert_eq!(line["school"], Uuid::from_u128(11).to_string());
        assert_eq!(line["req"], Uuid::from_u128(14).to_string());
        let mut keys: Vec<&str> = line.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["count", "env", "ev", "event", "lvl", "mode", "req", "rev", "role", "school", "surface"]
        );
    }

    #[test]
    fn push_telemetry_drops_unknown_values_and_keeps_valid_enums() {
        let (log, sink) = logger(Level::Info);
        let school = Uuid::from_u128(10);
        let req = Uuid::from_u128(11);
        let dispatch = Uuid::from_u128(12);
        log.emit(
            &Entry::push_skip(school)
                .dispatch(dispatch)
                .category("private-secret-category")
                .event(Some("private-secret-event"))
                .role("private-secret-role")
                .reason("ineligible"),
        );
        log.emit(
            &Entry::push_open(req, school)
                .dispatch(dispatch)
                .channel_code("fcm")
                .category("urgent_presence_requests")
                .event(Some("urgent_request_sent"))
                .role("guardian")
                .resolve_outcome("ok")
                .first_open(true)
                .time_to_open_ms(4500),
        );
        let lines = sink.lines();
        assert_eq!(lines.len(), 2);
        assert!(!lines[0].contains("private-secret"));
        let skip = parse(&lines[0]);
        assert_eq!(skip["ev"], "push_skip");
        assert!(skip.get("category").is_none() && skip.get("event").is_none() && skip.get("role").is_none());
        let open = parse(&lines[1]);
        assert_eq!(open["ev"], "push_open");
        assert_eq!(open["channel"], "fcm");
        assert_eq!(open["category"], "urgent_presence_requests");
        assert_eq!(open["event"], "urgent_request_sent");
        assert_eq!(open["role"], "guardian");
        assert_eq!(open["resolve_outcome"], "ok");
        assert_eq!(open["first_open"], true);
        assert_eq!(open["time_to_open_ms"], 4500);
    }
}
