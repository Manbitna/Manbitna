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
}

impl Operation {
    fn new(name: &'static str, started_ms: u64) -> Self {
        Self {
            name,
            started_ms,
            fingerprint: None,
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
    fn the_message_text_never_reaches_the_failure() {
        let trace = DbTrace::default();
        Protocol::default().read(&server_error("23514"), &mut trace.0.lock().unwrap(), 0);
        let rendered = format!("{:?}", trace.failure());
        assert!(!rendered.contains("private"), "{rendered}");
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
    /// Statements answered so far and the wall time they waited (feature 032 `db_q`, `db_ms`).
    statements: u32,
    db_wait_ms: u64,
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
        })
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
    ready: bool,
}

impl Protocol {
    fn read(&mut self, bytes: &[u8], state: &mut State, now: u64) {
        self.reader.feed(
            bytes,
            |tag| if tag == b'E' { 256 } else { 0 },
            |tag, prefix| {
                if tag == b'Z' {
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
                    state.failed = state
                        .queued
                        .front()
                        .copied()
                        .or(state.building)
                        .or(state.startup);
                    let mut fields = prefix;
                    while let Some((&code, rest)) = fields.split_first() {
                        let Some((value, tail)) = field(rest) else {
                            break;
                        };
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
                    state.queued.push_back(Operation::sql(sql, now));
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
