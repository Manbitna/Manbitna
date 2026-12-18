//! HTTP-only PostgreSQL socket diagnostics. SQL and bind values never enter a log.
//! A frontend Query or Sync expects one backend ReadyForQuery, in send order.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Operation {
    name: &'static str,
    fingerprint: Option<u64>,
    started_ms: u64,
    /// What a statement that changes data changes: its verb and table (feature 032 FR-031).
    write: Option<WriteKey>,
}

/// The verb and table of a statement that changes data. Both come from the statement template,
/// never from a bind value: the table is a validated identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WriteKey {
    op: &'static str,
    table: &'static str,
}

/// How many distinct tables one request may name; further ones are not counted.
const WRITE_KEYS_PER_REQUEST: usize = 16;

/// The table names the process has seen, as `&'static str`. The schema is fixed, so this stays small.
fn intern_table(name: &str) -> Option<&'static str> {
    use std::sync::OnceLock;
    static TABLES: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    let tables = TABLES.get_or_init(Default::default);
    let mut tables = tables.lock().ok()?;
    if let Some(found) = tables.iter().find(|t| **t == name) {
        return Some(found);
    }
    if tables.len() >= 512 {
        return None;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    tables.push(leaked);
    Some(leaked)
}

/// A table identifier as the schema writes it: lowercase letters, digits, underscore, one optional
/// schema dot, at most 63 characters per part. Anything else is not a table name we log.
fn table_identifier(token: &str) -> Option<&str> {
    let token = token.trim_matches(|c| c == '(' || c == ')' || c == ',');
    let token = token.strip_prefix("public.").unwrap_or(token);
    let valid = !token.is_empty()
        && token.len() <= 127
        && token
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
        && token.split('.').count() <= 2
        && token.split('.').all(|part| !part.is_empty() && part.len() <= 63);
    valid.then_some(token)
}

/// The first data-changing verb of a statement template and its table: `insert into t`,
/// `update t set`, `delete from t`. A row lock (`for update`) and an upsert's `do update set` are not
/// writes of their own. Anything unrecognised is `None`, never a guess.
fn write_of(sql: &[u8]) -> Option<WriteKey> {
    let text = std::str::from_utf8(sql).ok()?.to_ascii_lowercase();
    let tokens: Vec<&str> = text.split_ascii_whitespace().collect();
    for (i, token) in tokens.iter().enumerate() {
        let found = match *token {
            "insert" if tokens.get(i + 1) == Some(&"into") => Some(("insert", tokens.get(i + 2))),
            "delete" if tokens.get(i + 1) == Some(&"from") => {
                let at = if tokens.get(i + 2) == Some(&"only") { i + 3 } else { i + 2 };
                Some(("delete", tokens.get(at)))
            }
            "update" => {
                let Some(next) = tokens.get(i + 1) else { continue };
                let after = tokens.get(i + 2).copied();
                let after_alias = tokens.get(i + 3).copied();
                let is_update = !matches!(*next, "of" | "skip" | "nowait" | "set")
                    && (after == Some("set") || (matches!(after, Some("as")) && after_alias.is_some()) || tokens.get(i + 3) == Some(&"set"));
                is_update.then_some(("update", Some(next)))
            }
            _ => None,
        };
        if let Some((op, Some(table))) = found
            && let Some(table) = table_identifier(table)
            && let Some(table) = intern_table(table)
        {
            return Some(WriteKey { op, table });
        }
    }
    None
}

impl Operation {
    fn new(name: &'static str, started_ms: u64) -> Self {
        Self {
            name,
            started_ms,
            fingerprint: None,
            write: None,
        }
    }

    fn sql(sql: &[u8], now: u64) -> Self {
        let statement = sql.trim_ascii_start();
        let verb = statement
            .split(|byte| byte.is_ascii_whitespace() || *byte == b';')
            .next()
            .unwrap_or_default();
        let name = [
            ("select", "SELECT"),
            ("insert", "INSERT"),
            ("update", "UPDATE"),
            ("delete", "DELETE"),
            ("with", "WITH"),
            ("begin", "BEGIN"),
            ("begin", "START"),
            ("commit", "COMMIT"),
            ("rollback", "ROLLBACK"),
            ("savepoint", "SAVEPOINT"),
            ("release", "RELEASE"),
            ("set", "SET"),
            ("lock", "LOCK"),
        ]
        .into_iter()
        .find_map(|(name, keyword)| {
            keyword
                .as_bytes()
                .eq_ignore_ascii_case(verb)
                .then_some(name)
        })
        .unwrap_or("sql");
        let name = if name == "select" || name == "insert" {
            std::str::from_utf8(sql)
                .ok()
                .and_then(|sql| {
                    [
                        ("app.begin_request(", "begin_school_context"),
                        ("app.my_memberships(", "resolve_membership"),
                        ("app.desired_sessions(", "calculate_desired_sessions"),
                        ("INSERT INTO timetable_slots", "insert_timetable_slot"),
                        (
                            "INSERT INTO teaching_assignments",
                            "insert_teaching_assignment",
                        ),
                    ]
                    .into_iter()
                    .find_map(|(sql_part, label)| sql.contains(sql_part).then_some(label))
                })
                .unwrap_or(name)
        } else {
            name
        };
        // FNV-1a, stable across builds. It identifies the statement template without printing it.
        let fingerprint = sql.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
        Self {
            name,
            fingerprint: Some(fingerprint),
            started_ms: now,
            write: write_of(sql),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(tag: u8, payload: &[u8]) -> Vec<u8> {
        let mut frame = vec![tag];
        frame.extend_from_slice(&((payload.len() as u32 + 4).to_be_bytes()));
        frame.extend_from_slice(payload);
        frame
    }

    #[test]
    fn identifies_fragmented_and_pipelined_statements_without_bind_values() {
        let mut protocol = Protocol::default();
        let mut state = State {
            startup: Some(Operation::new("postgres_startup", 0)),
            ..State::default()
        };
        let ready = frame(b'Z', b"I");
        protocol.read(&ready[..2], &mut state, 0);
        assert!(state.startup.is_some());
        protocol.read(&ready[2..], &mut state, 0);
        assert!(state.startup.is_none());

        let mut bytes = frame(
            b'P',
            b"statement\0SELECT name FROM students WHERE id = $1\0\0\0",
        );
        bytes.extend(frame(
            b'B',
            b"\0statement\0private name and other parameter bytes",
        ));
        bytes.extend(frame(b'E', b"\0\0\0\0\0"));
        bytes.extend(frame(b'S', b""));
        bytes.extend(frame(b'Q', b"COMMIT\0"));
        for chunk in bytes.chunks(3) {
            protocol.write(chunk, &mut state, 10);
        }
        let first = Operation::sql(b"SELECT name FROM students WHERE id = $1", 10);
        assert_eq!(state.queued.front(), Some(&first));
        protocol.read(&frame(b'D', b"arbitrary unpublished data"), &mut state, 0);
        assert_eq!(state.queued.front(), Some(&first));
        protocol.read(&ready, &mut state, 0);
        assert_eq!(state.queued.front().unwrap().name, "commit");

        protocol.read(
            &frame(b'E', b"SERROR\0C58000\0Mprivate database message\0\0"),
            &mut state,
            0,
        );
        assert!(state.transport_failed);
        assert_eq!(
            state.sqlstate.map(|code| code.as_str().to_owned()).as_deref(),
            Some("58000")
        );
        assert_eq!(state.fault, Some(app::obs::Fault::ServerError));
        assert_eq!(state.failed, state.queued.front().copied());
        protocol.read(&ready, &mut state, 0);
        assert!(state.queued.is_empty());
        assert_eq!(state.failed.unwrap().name, "commit");
    }

    #[test]
    fn bind_framing_keeps_only_the_names_even_when_split() {
        let mut frames = Frames::default();
        let bind = frame(b'B', b"portal\0statement\0a sensitive value\0");
        let mut prefixes = Vec::new();
        for chunk in bind.chunks(2) {
            frames.feed(chunk, |_| 128, |_, prefix| prefixes.push(prefix.to_vec()));
        }
        assert_eq!(prefixes, [b"portal\0statement\0".to_vec()]);
    }

    fn server_error(code: &str) -> Vec<u8> {
        frame(
            b'E',
            format!("SERROR\0C{code}\0Mprivate database message\0\0").as_bytes(),
        )
    }

    /// Feature 032 FR-025: the database's own code is kept for every error, and only the codes of
    /// the connection, system and shutdown classes make the failure a transport one.
    #[test]
    fn a_server_error_keeps_its_sqlstate_and_only_some_classes_are_transport() {
        for (code, transport) in [("08006", true), ("57P01", true), ("58P01", true), ("23514", false), ("42P01", false)] {
            let trace = DbTrace::default();
            Protocol::default().read(&server_error(code), &mut trace.0.lock().unwrap(), 0);
            let failure = trace.failure().expect("a server error is a failure");
            assert_eq!(failure.fault, app::obs::Fault::ServerError);
            assert_eq!(failure.sqlstate.unwrap().as_str(), code);
            assert_eq!(trace.transport_failed(), transport, "{code}");
        }
    }

    #[test]
    fn the_whole_error_text_is_kept_for_now() {
        let trace = DbTrace::default();
        let error = frame(b'E', b"SERROR\0C58000\0Mproxy says no\0Dwhile reading\0\0");
        Protocol::default().read(&error, &mut trace.0.lock().unwrap(), 0);
        assert_eq!(
            trace.failure().unwrap().text.as_deref(),
            Some("S=ERROR | C=58000 | M=proxy says no | D=while reading")
        );
    }

    #[test]
    fn the_place_in_postgres_source_is_kept() {
        let trace = DbTrace::default();
        let error = frame(
            b'E',
            b"SERROR\0C58000\0Mcould not do private thing\0Fmd.c\0L1234\0Rmdread\0\0",
        );
        Protocol::default().read(&error, &mut trace.0.lock().unwrap(), 0);
        let failure = trace.failure().unwrap();
        assert_eq!(failure.source.unwrap().as_str(), "md.c:1234:mdread");

        let odd = DbTrace::default();
        let error = frame(b'E', b"SERROR\0C58000\0Fmd c\0L1\0Rx;drop\0\0");
        Protocol::default().read(&error, &mut odd.0.lock().unwrap(), 0);
        assert!(odd.failure().unwrap().source.is_none());
    }

    #[test]
    fn a_close_with_an_operation_outstanding_is_a_failure_and_a_close_after_the_last_answer_is_not() {
        let idle = DbTrace::default();
        idle.peer_closed();
        assert!(idle.failure().is_none());
        assert!(!idle.transport_failed());

        let busy = DbTrace::default();
        busy.0.lock().unwrap().queued.push_back(Operation::new("postgres_sync", 0));
        busy.peer_closed();
        assert_eq!(busy.failure().unwrap().fault, app::obs::Fault::PeerClosed);
        assert!(busy.transport_failed());
    }

    fn key(sql: &str) -> Option<(&'static str, &'static str)> {
        write_of(sql.as_bytes()).map(|k| (k.op, k.table))
    }

    /// Feature 032 FR-031: the verb and table of a write come from the template; a row lock, an
    /// upsert's update branch and a read are not writes, and nothing else is guessed.
    #[test]
    fn a_write_is_named_by_its_verb_and_table_and_nothing_else_is_guessed() {
        assert_eq!(key("INSERT INTO attendance_marks (a, b) VALUES ($1, $2)"), Some(("insert", "attendance_marks")));
        assert_eq!(key("UPDATE public.students SET name = $1 WHERE id = $2"), Some(("update", "students")));
        assert_eq!(key("update students s set status = $1"), Some(("update", "students")));
        assert_eq!(key("DELETE FROM group_enrolments WHERE id = $1"), Some(("delete", "group_enrolments")));
        assert_eq!(
            key("WITH x AS (SELECT 1) INSERT INTO notices (a) SELECT a FROM x ON CONFLICT (a) DO UPDATE SET b = 1"),
            Some(("insert", "notices"))
        );
        assert_eq!(key("SELECT * FROM students WHERE id = $1 FOR UPDATE"), None);
        assert_eq!(key("SELECT * FROM students FOR UPDATE OF students SKIP LOCKED"), None);
        assert_eq!(key("SELECT name FROM students"), None);
        assert_eq!(key("INSERT INTO \"weird name\" VALUES ($1)"), None);
        assert_eq!(key("INSERT INTO a.b.c VALUES ($1)"), None);
        assert_eq!(key("UPDATE"), None);
    }

    #[test]
    fn rows_come_from_the_tag_only_when_its_verb_matches() {
        assert_eq!(rows_of(b"INSERT 0 23\0", "insert"), Some(23));
        assert_eq!(rows_of(b"UPDATE 5\0", "update"), Some(5));
        assert_eq!(rows_of(b"DELETE 2\0", "delete"), Some(2));
        assert_eq!(rows_of(b"UPDATE 5\0", "insert"), None);
        assert_eq!(rows_of(b"SELECT 4\0", "update"), None);
    }

    /// A pipelined batch: a write, a read and a write. Each CommandComplete is matched to the
    /// statement sent in that position, and a backend error discards the rest of the batch.
    #[test]
    fn rows_are_matched_to_the_statement_in_the_same_position() {
        let mut protocol = Protocol::default();
        let mut state = State::default();
        let ready = frame(b'Z', b"I");
        protocol.read(&ready, &mut state, 0);
        let mut batch = Vec::new();
        for (name, sql) in [
            ("a", "INSERT INTO attendance_marks (x) VALUES ($1)"),
            ("b", "SELECT 1"),
            ("c", "UPDATE sessions SET x = $1"),
        ] {
            batch.extend(frame(b'P', format!("{name}\0{sql}\0\0\0").as_bytes()));
            batch.extend(frame(b'B', format!("\0{name}\0\0\0\0\0\0").as_bytes()));
            batch.extend(frame(b'E', b"\0\0\0\0\0"));
        }
        batch.extend(frame(b'S', b""));
        protocol.write(&batch, &mut state, 1);
        for tag in [&b"INSERT 0 23\0"[..], b"SELECT 1\0", b"UPDATE 7\0"] {
            protocol.read(&frame(b'C', tag), &mut state, 2);
        }
        protocol.read(&ready, &mut state, 3);
        assert_eq!(
            state.writes,
            vec![
                WriteStat { op: "insert", table: "attendance_marks", statements: 1, rows: 23 },
                WriteStat { op: "update", table: "sessions", statements: 1, rows: 7 },
            ]
        );
        assert!(protocol.executing.is_empty());

        // An error in the first statement skips the rest: nothing is counted for them.
        let mut again = Vec::new();
        again.extend(frame(b'B', b"\0a\0\0\0\0\0\0"));
        again.extend(frame(b'E', b"\0\0\0\0\0"));
        again.extend(frame(b'B', b"\0c\0\0\0\0\0\0"));
        again.extend(frame(b'E', b"\0\0\0\0\0"));
        again.extend(frame(b'S', b""));
        protocol.write(&again, &mut state, 4);
        protocol.read(&frame(b'E', b"SERROR\0C23514\0Mx\0\0"), &mut state, 5);
        protocol.read(&ready, &mut state, 6);
        assert_eq!(state.writes.len(), 2);
        assert_eq!(state.writes[0].statements, 1);
    }

    #[test]
    fn the_first_sign_of_failure_wins() {
        let trace = DbTrace::default();
        Protocol::default().read(&server_error("57P01"), &mut trace.0.lock().unwrap(), 0);
        trace.connection_failed(app::obs::Fault::SocketRead);
        let failure = trace.failure().unwrap();
        assert_eq!(failure.fault, app::obs::Fault::ServerError);
        assert_eq!(failure.sqlstate.unwrap().as_str(), "57P01");

        let broken = DbTrace::default();
        broken.connection_failed(app::obs::Fault::Connect);
        assert_eq!(broken.failure().unwrap().fault, app::obs::Fault::Connect);
        assert!(broken.failure().unwrap().sqlstate.is_none());
    }
}

#[derive(Default)]
struct State {
    startup: Option<Operation>,
    writing: Option<Operation>,
    building: Option<Operation>,
    queued: VecDeque<Operation>,
    failed: Option<Operation>,
    transport_failed: bool,
    /// The first sign of failure and, for a server error, its SQLSTATE (feature 032 FR-025).
    fault: Option<app::obs::Fault>,
    sqlstate: Option<app::obs::SqlState>,
    source: Option<app::obs::PgSource>,
    text: Option<String>,
    /// Statements answered so far and the wall time they waited (feature 032 `db_q`, `db_ms`).
    statements: u32,
    db_wait_ms: u64,
    /// Data-changing statements answered so far, by verb and table (feature 032 FR-031).
    writes: Vec<WriteStat>,
}

/// One verb on one table within a request: statements run and rows changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteStat {
    pub op: &'static str,
    pub table: &'static str,
    pub statements: u32,
    pub rows: u64,
}

impl State {
    fn record_write(&mut self, key: WriteKey, rows: Option<u64>) {
        let at = self.writes.iter().position(|w| w.op == key.op && w.table == key.table);
        match at {
            Some(i) => {
                self.writes[i].statements += 1;
                self.writes[i].rows += rows.unwrap_or(0);
            }
            None if self.writes.len() < WRITE_KEYS_PER_REQUEST => self.writes.push(WriteStat {
                op: key.op,
                table: key.table,
                statements: 1,
                rows: rows.unwrap_or(0),
            }),
            None => {}
        }
    }
}

/// The row count of a CommandComplete tag (`INSERT 0 23`, `UPDATE 5`, `DELETE 2`) when its verb is
/// the one the statement was classified as; otherwise unknown.
fn rows_of(tag: &[u8], op: &str) -> Option<u64> {
    let text = std::str::from_utf8(field(tag).map_or(tag, |(t, _)| t)).ok()?;
    let mut parts = text.split(' ');
    if !parts.next()?.eq_ignore_ascii_case(op) {
        return None;
    }
    parts.last()?.parse().ok()
}

#[derive(Clone, Default)]
pub struct DbTrace(Arc<Mutex<State>>);

impl DbTrace {
    pub fn connecting(&self) {
        self.0.lock().unwrap().startup =
            Some(Operation::new("postgres_startup", crate::runtime::now_ms()));
    }

    pub fn connection_failed(&self, fault: app::obs::Fault) {
        let mut state = self.0.lock().unwrap();
        state.transport_failed = true;
        state.fault.get_or_insert(fault);
        state.failed = state
            .queued
            .front()
            .copied()
            .or(state.building)
            .or(state.startup)
            .or(state.writing)
            .or(state.failed);
    }

    /// The other end closed the connection. It counts as a failure only while an operation is
    /// outstanding; a close after the last answer is the ordinary end of a request.
    pub fn peer_closed(&self) {
        let outstanding = {
            let state = self.0.lock().unwrap();
            !state.queued.is_empty()
                || state.building.is_some()
                || state.startup.is_some()
                || state.writing.is_some()
        };
        if outstanding {
            self.connection_failed(app::obs::Fault::PeerClosed);
        }
    }

    /// What the database did wrong, for the summary line and the `db_wait` entry (FR-025).
    pub fn failure(&self) -> Option<app::obs::DbFailure> {
        let state = self.0.lock().unwrap();
        state.fault.map(|fault| app::obs::DbFailure {
            fault,
            sqlstate: state.sqlstate,
            source: state.source.clone(),
            text: state.text.clone(),
        })
    }

    /// The data-changing statements of the request, by verb and table (FR-031).
    pub fn writes(&self) -> Vec<WriteStat> {
        self.0.lock().unwrap().writes.clone()
    }

    pub fn transport_failed(&self) -> bool {
        self.0.lock().unwrap().transport_failed
    }

    pub fn operation_failed(&self) -> bool {
        self.0.lock().unwrap().failed.is_some()
    }

    /// Statements answered and the wall time spent waiting for them, for the request's summary line.
    pub fn statements(&self) -> (u32, u64) {
        let state = self.0.lock().unwrap();
        (state.statements, state.db_wait_ms)
    }

    /// The `db_wait` entry of a request that ended at its deadline or on a database failure: the
    /// operation outstanding and its elapsed time, or `none` when the timer fired with no database
    /// operation outstanding. The fingerprint is the hash of the statement template, never the SQL.
    pub fn wait_entry(
        &self,
        id: app::http::RequestId,
        outcome: &str,
        request_ms: u64,
    ) -> app::obs::Entry {
        use app::obs::{Entry, Kind, Level, Outcome};
        let state = self.0.lock().unwrap();
        let operation = if outcome == "deadline" {
            state
                .queued
                .front()
                .copied()
                .or(state.building)
                .or(state.startup)
                .or(state.writing)
        } else {
            state.failed
        };
        let outcome = if outcome == "deadline" {
            Outcome::TimedOut
        } else {
            Outcome::Failed
        };
        let entry = Entry::new(Level::Error, Kind::DbWait)
            .req(id.0)
            .ms(request_ms)
            .outcome(outcome)
            .db_failure(state.fault.map(|fault| app::obs::DbFailure {
                fault,
                sqlstate: state.sqlstate,
                source: state.source.clone(),
                text: state.text.clone(),
            }));
        match operation {
            None => entry.operation("none", 0, 0),
            Some(operation) => {
                let elapsed_ms = crate::runtime::now_ms().saturating_sub(operation.started_ms);
                entry.operation(
                    operation.name,
                    elapsed_ms,
                    operation.fingerprint.unwrap_or_default(),
                )
            }
        }
    }
}

// Only diagnostics use this parser. The socket always forwards bytes unchanged. The retained
// prefixes cover statement templates and generated statement names, never result or bind values.
const SQL_PREFIX_BYTES: usize = 16 * 1024;
const NAME_PREFIX_BYTES: usize = 128;

#[derive(Default)]
struct Frames {
    header: [u8; 5],
    header_len: usize,
    remaining: usize,
    prefix: Vec<u8>,
    disabled: bool,
}

impl Frames {
    fn feed(
        &mut self,
        mut bytes: &[u8],
        capture: impl Fn(u8) -> usize,
        mut frame: impl FnMut(u8, &[u8]),
    ) {
        while !bytes.is_empty() && !self.disabled {
            if self.header_len < self.header.len() {
                let count = bytes.len().min(self.header.len() - self.header_len);
                self.header[self.header_len..self.header_len + count]
                    .copy_from_slice(&bytes[..count]);
                self.header_len += count;
                bytes = &bytes[count..];
                if self.header_len < self.header.len() {
                    return;
                }
                let length = u32::from_be_bytes(self.header[1..].try_into().unwrap());
                if length < 4 || length > i32::MAX as u32 {
                    self.disabled = true;
                    return;
                }
                self.remaining = (length - 4) as usize;
            }
            let tag = self.header[0];
            let count = bytes.len().min(self.remaining);
            let mut keep = count.min(capture(tag).saturating_sub(self.prefix.len()));
            if tag == b'B' {
                // In a Bind frame only the portal and statement names precede the parameters.
                let mut names_left =
                    2_usize.saturating_sub(self.prefix.iter().filter(|byte| **byte == 0).count());
                if names_left == 0 {
                    keep = 0;
                } else if let Some(end) = bytes[..keep].iter().position(|byte| {
                    if *byte == 0 {
                        names_left -= 1;
                    }
                    names_left == 0
                }) {
                    keep = end + 1;
                }
            }
            self.prefix.extend_from_slice(&bytes[..keep]);
            bytes = &bytes[count..];
            self.remaining -= count;
            if self.remaining == 0 {
                frame(tag, &self.prefix);
                self.prefix.clear();
                self.header_len = 0;
            }
        }
    }
}

/// Every field of an error response as `code=value` pairs separated by ` | `, control characters
/// turned into spaces, cut to 1 KiB. TEMPORARY (FR-033): the message and its detail can quote data.
fn error_text(prefix: &[u8]) -> String {
    let mut out = String::new();
    let mut fields = prefix;
    while let Some((&code, rest)) = fields.split_first() {
        if code == 0 {
            break;
        }
        let Some((value, tail)) = field(rest) else { break };
        if !out.is_empty() {
            out.push_str(" | ");
        }
        out.push(code as char);
        out.push('=');
        out.extend(String::from_utf8_lossy(value).chars().map(|c| if c.is_control() { ' ' } else { c }));
        fields = tail;
    }
    if out.len() > 1024 {
        let mut end = 1024;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
    }
    out
}

fn field(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = bytes.iter().position(|byte| *byte == 0)?;
    Some((&bytes[..end], &bytes[end + 1..]))
}

#[derive(Default)]
struct Protocol {
    reader: Frames,
    writer: Frames,
    statements: HashMap<Vec<u8>, Operation>,
    portals: HashMap<Vec<u8>, Operation>,
    /// The statements sent and not yet answered with CommandComplete, in send order. A backend error
    /// or ReadyForQuery ends the batch, so the queue restarts empty and cannot drift.
    executing: VecDeque<Option<WriteKey>>,
    ready: bool,
}

impl Protocol {
    fn read(&mut self, bytes: &[u8], state: &mut State, now: u64) {
        self.reader.feed(
            bytes,
            |tag| match tag {
                b'E' => 4096,
                b'C' => 32,
                _ => 0,
            },
            |tag, prefix| {
                if tag == b'C' || tag == b'I' {
                    if let Some(key) = self.executing.pop_front().flatten() {
                        state.record_write(key, rows_of(prefix, key.op));
                    }
                }
                if tag == b'Z' {
                    self.executing.clear();
                    if self.ready
                        && let Some(done) = state.queued.pop_front()
                    {
                        state.statements += 1;
                        state.db_wait_ms += now.saturating_sub(done.started_ms);
                    }
                    self.ready = true;
                    state.startup = None;
                }
                if tag == b'E' {
                    // The backend skips the rest of the batch up to the next Sync.
                    self.executing.clear();
                    state.failed = state
                        .queued
                        .front()
                        .copied()
                        .or(state.building)
                        .or(state.startup);
                    let mut fields = prefix;
                    let (mut file, mut line, mut routine) = (None, None, None);
                    while let Some((&code, rest)) = fields.split_first() {
                        let Some((value, tail)) = field(rest) else {
                            break;
                        };
                        match code {
                            b'F' => file = Some(value),
                            b'L' => line = Some(value),
                            b'R' => routine = Some(value),
                            _ => {}
                        }
                        if code == b'C' {
                            if state.sqlstate.is_none() {
                                state.sqlstate = app::obs::SqlState::parse(value);
                            }
                            state.fault.get_or_insert(app::obs::Fault::ServerError);
                            if value.starts_with(b"08")
                                || value.starts_with(b"58")
                                || value == b"57P01"
                            {
                                state.transport_failed = true;
                            }
                        }
                        fields = tail;
                    }
                    if state.text.is_none() {
                        state.text = Some(error_text(prefix));
                    }
                    if state.source.is_none()
                        && let (Some(file), Some(routine)) = (file, routine)
                    {
                        state.source = app::obs::PgSource::parse(file, line, routine);
                    }
                }
            },
        );
    }

    fn write(&mut self, bytes: &[u8], state: &mut State, now: u64) {
        // The untagged startup packet and authentication messages precede the first ReadyForQuery.
        if !self.ready {
            return;
        }
        self.writer.feed(
            bytes,
            |tag| match tag {
                b'Q' | b'P' => SQL_PREFIX_BYTES,
                b'B' | b'E' | b'C' => NAME_PREFIX_BYTES,
                _ => 0,
            },
            |tag, prefix| match tag {
                b'Q' => {
                    let sql = field(prefix).map_or(prefix, |(sql, _)| sql);
                    let operation = Operation::sql(sql, now);
                    // One answer per statement; a batch of several keeps the queue honest with blanks.
                    let parts = sql.split(|byte| *byte == b';').filter(|p| !p.trim_ascii().is_empty()).count();
                    self.executing.push_back(if parts == 1 { operation.write } else { None });
                    for _ in 1..parts {
                        self.executing.push_back(None);
                    }
                    state.queued.push_back(operation);
                }
                b'P' => {
                    if let Some((name, tail)) = field(prefix) {
                        let sql = field(tail).map_or(tail, |(sql, _)| sql);
                        let operation = Operation::sql(sql, now);
                        self.statements.insert(name.to_vec(), operation);
                        state.building = Some(operation);
                    }
                }
                b'B' => {
                    if let Some((portal, statement)) = field(prefix)
                        && let Some((name, _)) = field(statement)
                        && let Some(operation) = self.statements.get(name).copied()
                    {
                        let operation = Operation {
                            started_ms: now,
                            ..operation
                        };
                        self.portals.insert(portal.to_vec(), operation);
                        state.building = Some(operation);
                    }
                }
                b'E' => {
                    self.executing.push_back(
                        field(prefix)
                            .and_then(|(name, _)| self.portals.get(name))
                            .and_then(|operation| operation.write),
                    );
                    if let Some((name, _)) = field(prefix)
                        && let Some(operation) = self.portals.get(name).copied()
                    {
                        state.building = Some(Operation {
                            started_ms: now,
                            ..operation
                        });
                    }
                }
                b'C' => {
                    if let Some((&kind, rest)) = prefix.split_first()
                        && let Some((name, _)) = field(rest)
                    {
                        if kind == b'S' {
                            self.statements.remove(name);
                        } else if kind == b'P' {
                            self.portals.remove(name);
                        }
                    }
                }
                b'S' => {
                    let operation = state
                        .building
                        .take()
                        .unwrap_or_else(|| Operation::new("postgres_sync", now));
                    state.queued.push_back(operation);
                }
                _ => {}
            },
        );
    }
}

pub struct TracedSocket {
    socket: Option<worker::Socket>,
    context: Arc<worker::Context>,
    trace: DbTrace,
    protocol: Protocol,
    writing: bool,
}

impl TracedSocket {
    pub fn new(socket: worker::Socket, context: Arc<worker::Context>, trace: DbTrace) -> Self {
        Self {
            socket: Some(socket),
            context,
            trace,
            protocol: Protocol::default(),
            writing: false,
        }
    }
}

impl Drop for TracedSocket {
    fn drop(&mut self) {
        if let Some(mut socket) = self.socket.take() {
            self.context.wait_until(async move {
                let _ = socket.close().await;
            });
        }
    }
}

impl AsyncRead for TracedSocket {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let start = buffer.filled().len();
        let wanted = buffer.remaining() > 0;
        let result = Pin::new(self.socket.as_mut().unwrap()).poll_read(cx, buffer);
        let this = &mut *self;
        if let Poll::Ready(Ok(())) = &result {
            let bytes = &buffer.filled()[start..];
            if bytes.is_empty() {
                if wanted {
                    this.trace.peer_closed();
                }
            } else {
                this.protocol.read(
                    bytes,
                    &mut this.trace.0.lock().unwrap(),
                    crate::runtime::now_ms(),
                );
            }
        }
        if matches!(&result, Poll::Ready(Err(_))) {
            this.trace.connection_failed(app::obs::Fault::SocketRead);
        }
        result
    }
}

impl AsyncWrite for TracedSocket {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        // The Worker socket submits the entire slice once and polls the same JS write promise
        // until completion. Observe on submission so an early reply can be correlated.
        if !self.writing {
            let this = &mut *self;
            let now = crate::runtime::now_ms();
            let mut state = this.trace.0.lock().unwrap();
            this.protocol.write(bytes, &mut state, now);
            state.writing = Some(Operation::new("postgres_socket_write", now));
            this.writing = true;
        }
        let result = Pin::new(self.socket.as_mut().unwrap()).poll_write(cx, bytes);
        let this = &mut *self;
        if matches!(&result, Poll::Ready(Err(_))) {
            this.trace.connection_failed(app::obs::Fault::SocketWrite);
        }
        if result.is_ready() {
            this.trace.0.lock().unwrap().writing = None;
            this.writing = false;
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(self.socket.as_mut().unwrap()).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(self.socket.as_mut().unwrap()).poll_shutdown(cx)
    }
}
