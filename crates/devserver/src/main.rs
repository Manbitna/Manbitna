//! Development server (feature 009 T007, T030).
//!
//! ```text
//! devserver                      serve the app Router and static/ on http://localhost:8787
//! devserver snapshot <path>      write the self-contained /design snapshot to <path>
//! ```
//!
//! With `DATABASE_URL_APP` set (a `postgres://` URL of the `manbitna_app` role, for example
//! `postgres://manbitna_app@localhost/manbitna`), the server connects a local pool
//! (deadpool-postgres) and adds it to the router as `Extension<app::http::Db>`: the devserver's
//! counterpart of the Worker's per-request Hyperdrive connection (feature 001 T031, T028). Without
//! it, nothing needs a database and `/design` is served as before.
//!
//! `Extension<app::services::Services>` is always present, with local stand-ins: emails print to
//! this console (the dev mailer; invitations skip the queue and the daily quota), logos are files in
//! a local directory (`target/devserver-logos/<port>`, emptied on a fresh database; `MANBITNA_LOGO_DIR`
//! overrides it), and sign-in codes are limited per client address in memory (`MANBITNA_CODE_LIMIT`
//! requests per minute, default 10, `0` for none). `OTP_PEPPER` comes from the environment; without
//! it a random one lives for this run.
//!
//! Session generation (feature 003) runs here too, without Cloudflare: publishing a timetable sends its
//! generation windows to an in-process stand-in for `TIMETABLE_QUEUE` (`InProcessTimetable`), whose consumer is
//! the Worker's own `app::jobs::materialise`, one background task per message, following a catch-up's
//! remainder window by window. A dev trigger stands in for the dispatch table's daily tick and sends the
//! catch-up every `MANBITNA_CATCH_UP_MINUTES` minutes (default 1440; `0` turns it off).
//!
//! Attendance events (feature 004) run here too: the transactional outbox is announced on an in-process stand-in
//! for `EVENTS_QUEUE` (`InProcessEvents`), whose consumer only acknowledges the rows (feature 005 delivers them),
//! and a dev timer stands in for the dispatch table's every-tick `outbox_sweep` every `MANBITNA_SWEEP_MINUTES`
//! minutes (default 10; `0` turns it off).
//!
//! `/dev/outbox` (devserver only, never in the app router) lists the emails the dev mailer has
//! "sent", as JSON, so the end-to-end tests can read an invitation link or a sign-in code.
//!
//! With `MANBITNA_FRESH_DATABASE=1` and `DATABASE_URL_OWNER` (an owner login on a throwaway server,
//! for example `postgres://postgres@localhost:54329/postgres`), the server first creates the
//! database `mb_dev_<port>` (dropping an old one), runs the migrations, loads the fictional fixture
//! schools and connects as `manbitna_app`: a clean, seeded database for each run. The seeded
//! invitation links are printed.
//!
//! The demo school (feature 010): built with `--features demo` and started with `MANBITNA_DEMO=1`, the
//! server serves the demo entrance at `/`. With `MANBITNA_FRESH_DATABASE=1` the fresh database is a
//! demo one: `migrate up --demo` and `seed demo-template` instead of the test fixtures. A demo server
//! refuses a database that holds a school that is neither the template nor a copy, runs the cleanup
//! (`app.demo_erase_expired`) on a timer standing in for the cron tick (`MANBITNA_DEMO_CLEANUP_SECONDS`,
//! default 600), and takes its limits from `MANBITNA_DEMO_MAX_COPIES` (150) and
//! `MANBITNA_DEMO_COPIES_PER_HOUR` (10). `MANBITNA_BIND` sets the listen address (`0.0.0.0` inside a
//! container; the port stays `MANBITNA_PORT`).
//!
//! Static files are served at the site root (`/css/tokens.css`, `/fonts/…`, `/icons.svg`), the
//! same URLs Workers Static Assets serves from `static/` in production. Run it from the
//! repository root, or set `MANBITNA_ROOT`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use std::sync::Arc;

use app::Config;
use app::design::SnapshotAssets;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{EventsJobs, EventsMessage, EventsQueue, TimetableJobs, TimetableMessage, TimetableQueue};
use app::mail::QueueError;
#[cfg(not(feature = "demo"))]
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueuedInvitation, Quota, render_invitation,
};
use app::services::{
    LogoStore, MemoryRateLimiter, RateLimiter, Services, Settings, StoreError, StoredObject, Unlimited,
};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;
use base64::Engine as _;
use tower_http::services::ServeDir;

/// Default listen address; `MANBITNA_PORT` overrides the port (parallel checkouts, tests).
const DEFAULT_PORT: &str = "8787";

fn plain_http_webkit(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) != Some("https")
        && headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).is_some_and(|agent| {
            agent.contains("AppleWebKit")
                && !["Chrome", "Chromium", "Edg"].iter().any(|name| agent.contains(*name))
        })
}

fn restore_session_cookie(headers: &mut HeaderMap, webkit: bool) {
    let has_cookie = |name: &str| {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .any(|cookie| cookie.trim_start().starts_with(name))
    };
    if !webkit && (!has_cookie("mb_session=") || has_cookie("__Host-mb_session=")) {
        return;
    }
    for (name, value) in headers.iter_mut() {
        if name != header::COOKIE {
            continue;
        }
        let Ok(raw) = value.to_str() else { continue };
        let rewritten = raw
            .split(';')
            .map(|cookie| {
                let trimmed = cookie.trim_start();
                match trimmed.strip_prefix("mb_session=") {
                    Some(token) => format!("{}__Host-mb_session={token}", &cookie[..cookie.len() - trimmed.len()]),
                    None => cookie.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(";");
        if rewritten != raw && let Ok(mut rewritten) = HeaderValue::from_str(&rewritten) {
            rewritten.set_sensitive(value.is_sensitive());
            *value = rewritten;
        }
    }
}

fn webkit_response_cookies(headers: &mut HeaderMap) {
    for (name, value) in headers.iter_mut() {
        if name != header::SET_COOKIE {
            continue;
        }
        let Ok(raw) = value.to_str() else { continue };
        let mut parts = raw.split(';');
        let cookie = parts.next().unwrap_or_default();
        let mut rewritten = match cookie.strip_prefix("__Host-mb_session=") {
            Some(token) => format!("mb_session={token}"),
            None => cookie.to_string(),
        };
        for attribute in parts {
            if !attribute.trim().eq_ignore_ascii_case("secure") {
                rewritten.push(';');
                rewritten.push_str(attribute);
            }
        }
        if rewritten != raw && let Ok(mut rewritten) = HeaderValue::from_str(&rewritten) {
            rewritten.set_sensitive(value.is_sensitive());
            *value = rewritten;
        }
    }
}

/// Safari rejects Secure and __Host- cookies on HTTP loopback; production cookies stay in the app.
async fn local_webkit_cookies(mut request: Request, next: Next) -> Response {
    let webkit = plain_http_webkit(request.headers());
    restore_session_cookie(request.headers_mut(), webkit);
    let mut response = next.run(request).await;
    if webkit {
        webkit_response_cookies(response.headers_mut());
    }
    response
}

/// Whether this run serves the demo school (`MANBITNA_DEMO=1`). Without the `demo` feature a request
/// for it is an error rather than being ignored: a plain devserver must never pretend to be the demo.
fn demo_mode() -> Result<bool, String> {
    let asked = std::env::var("MANBITNA_DEMO").is_ok_and(|v| v == "1");
    if cfg!(feature = "demo") {
        if !asked {
            return Err("this devserver was built with the demo feature: set MANBITNA_DEMO=1 to serve the demo school".into());
        }
        Ok(true)
    } else if asked {
        Err("MANBITNA_DEMO=1 needs a devserver built with --features demo".into())
    } else {
        Ok(false)
    }
}

/// Files served from `static/` carry no version in their URL: without this a browser keeps the old
/// stylesheet after an update. The Worker's static assets already answer this way.
async fn revalidate_static(mut res: axum::response::Response) -> axum::response::Response {
    if res.headers().contains_key("last-modified") {
        res.headers_mut().insert("cache-control", axum::http::HeaderValue::from_static("no-cache"));
    }
    res
}

/// The address to listen on: `MANBITNA_BIND` (a host, or host:port), else the loopback.
fn listen_address(port: &str) -> String {
    match std::env::var("MANBITNA_BIND").ok().filter(|v| !v.trim().is_empty()) {
        Some(bind) if bind.contains(':') && !bind.starts_with('[') && bind.matches(':').count() == 1 => bind,
        Some(bind) => format!("{bind}:{port}"),
        None => format!("127.0.0.1:{port}"),
    }
}

fn repo_root() -> PathBuf {
    if let Some(root) = std::env::var_os("MANBITNA_ROOT") {
        return PathBuf::from(root);
    }
    // crates/devserver -> repository root (works for `cargo run` from anywhere in the repo).
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    std::fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn read_text(root: &Path, rel: &str) -> Result<String, String> {
    String::from_utf8(read(root, rel)?).map_err(|e| format!("{rel}: {e}"))
}

fn snapshot(root: &Path, out: &Path) -> Result<(), String> {
    let b64 = |rel: &str| -> Result<String, String> {
        Ok(base64::engine::general_purpose::STANDARD.encode(read(root, rel)?))
    };
    let assets = SnapshotAssets {
        tokens_css: read_text(root, "static/css/tokens.css")?,
        base_css: read_text(root, "static/css/base.css")?,
        design_css: read_text(root, "static/css/design.css")?,
        components_css: read_text(root, "static/css/components.css")?,
        kufi_woff2_b64: b64("static/fonts/noto-kufi-arabic.woff2")?,
        plex400_woff2_b64: b64("static/fonts/plex-arabic-400.woff2")?,
        plex600_woff2_b64: b64("static/fonts/plex-arabic-600.woff2")?,
    };
    let html = app::design::render_snapshot(&assets).map_err(|e| e.to_string())?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(out, &html).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("devserver: wrote {} ({} bytes)", out.display(), html.len());
    Ok(())
}

/// The devserver's `Db`: one pooled connection per lease.
struct PoolSource(deadpool_postgres::Pool);

struct PoolHolder(deadpool_postgres::Object);

impl Holder for PoolHolder {
    fn get(&self) -> &tokio_postgres::Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut tokio_postgres::Client {
        &mut self.0
    }
}

impl Source for PoolSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move {
            let object = self
                .0
                .get()
                .await
                .map_err(|e| db::Error::Data(format!("pool: {e}")))?;
            Ok(Lease::new(PoolHolder(object)))
        })
    }
}

/// Sends invitations at once through the dev mailer: no queue, no quota. A demo build has no dev mailer:
/// its invitations go to the demo mailbox (`app::demo::mailer`).
#[cfg(not(feature = "demo"))]
struct InlineQueue(DevMailer);

#[cfg(not(feature = "demo"))]
impl EmailQueue for InlineQueue {
    fn enqueue<'a>(
        &'a self,
        message: &'a QueuedInvitation,
        _delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(
                &message.to,
                &message.content,
                Some(message.invitation_id.to_string()),
            )
            .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))
        })
    }
}

/// `TIMETABLE_QUEUE` without Cloudflare: each message runs the consumer (`app::jobs::materialise_all`) on a
/// background task of this process, so the windows of a publish are generated a moment after the response, and
/// a catch-up message's remainder is followed window by window.
struct InProcessTimetable(Db);

impl TimetableJobs for InProcessTimetable {
    fn send<'a>(&'a self, messages: &'a [TimetableMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            for message in messages {
                let (db, message) = (self.0.clone(), message.clone());
                tokio::spawn(async move {
                    let now_ms = Config::default().now_ms;
                    if let Err(e) = app::jobs::materialise_all(&db, message, now_ms()).await {
                        eprintln!("devserver: timetable.materialise failed: {e}");
                    }
                });
            }
            Ok(())
        })
    }
}

/// `EVENTS_QUEUE` without Cloudflare: each message is consumed on a background task of this process by the
/// attendance projector (`app::inbox::attendance::project`, 005 FR-028), and its inbox work is run in process
/// like `send_inbox`'s. Without inbox transports the events are only projected, so nothing piles up.
struct InProcessEvents(Db, Services);

impl EventsJobs for InProcessEvents {
    fn send<'a>(&'a self, messages: &'a [EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            for message in messages {
                let (db, message) = (self.0.clone(), message.clone());
                let (ports, settings) = (self.1.inbox.clone(), self.1.settings.clone());
                tokio::spawn(async move {
                    let now_ms = Config::default().now_ms;
                    let mut work: std::collections::VecDeque<_> = match app::inbox::attendance::project(&db, &message, now_ms()).await {
                        Ok(next) => next.into(),
                        Err(e) => {
                            eprintln!("devserver: attendance projection failed: {e}");
                            return;
                        }
                    };
                    let Some(ports) = ports else { return };
                    while let Some(job) = work.pop_front() {
                        match app::inbox::delivery::process(&db, &ports, &settings, job, now_ms()).await {
                            Ok(next) => work.extend(next),
                            Err(_) => eprintln!("devserver: inbox job failed"),
                        }
                    }
                });
            }
            Ok(())
        })
    }
    fn send_inbox<'a>(&'a self, messages: &'a [app::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            use app::inbox::delivery;
            let Some(ports) = self.1.inbox.clone() else {
                return Err(QueueError("inbox transports unavailable".into()));
            };
            let db = self.0.clone();
            let settings = self.1.settings.clone();
            let mut work: std::collections::VecDeque<_> = messages.iter().cloned().collect();
            tokio::spawn(async move {
                while let Some(message) = work.pop_front() {
                    let now_ms = Config::default().now_ms;
                    match delivery::process(&db, &ports, &settings, message, now_ms()).await {
                        Ok(next) => work.extend(next),
                        Err(_) => eprintln!("devserver: inbox job failed"),
                    }
                }
            });
            Ok(())
        })
    }
    /// 038 R6: the local queue honours the delay with a timer, then runs the work like `send_inbox`.
    fn send_inbox_delayed<'a>(&'a self, messages: &'a [app::inbox::delivery::Work], delay_secs: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let Some(ports) = self.1.inbox.clone() else {
                return Err(QueueError("inbox transports unavailable".into()));
            };
            let db = self.0.clone();
            let settings = self.1.settings.clone();
            let mut work: std::collections::VecDeque<_> = messages.iter().cloned().collect();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(u64::from(delay_secs))).await;
                while let Some(message) = work.pop_front() {
                    let now_ms = Config::default().now_ms;
                    match app::inbox::delivery::process(&db, &ports, &settings, message, now_ms()).await {
                        Ok(next) => work.extend(next),
                        Err(_) => eprintln!("devserver: inbox job failed"),
                    }
                }
            });
            Ok(())
        })
    }

}

/// The dev trigger of the `outbox_sweep` job: the Worker runs it on every tick of its one cron trigger; here a
/// timer runs the same job body.
fn spawn_outbox_sweep(db: Db, queue: EventsQueue, inbox_active: bool) {
    let minutes = std::env::var("MANBITNA_SWEEP_MINUTES").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(10);
    if minutes == 0 {
        return;
    }
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(std::time::Duration::from_secs(minutes * 60));
        timer.tick().await; // the first tick is immediate: skip it, the database was just seeded
        loop {
            timer.tick().await;
            let now_ms = Config::default().now_ms;
            match app::jobs::outbox_sweep(&db, queue.as_ref(), now_ms()).await {
                Ok(done) if done.resent > 0 => println!("devserver: outbox_sweep re-enqueued {} row(s)", done.resent),
                Ok(_) => {}
                Err(e) => eprintln!("devserver: outbox_sweep failed: {e}"),
            }
            if inbox_active && app::inbox::delivery::sweep(&db, queue.as_ref(), now_ms()).await.is_err() {
                eprintln!("devserver: inbox sweep failed");
            }
        }
    });
}

/// A queue for a devserver that has no database: nothing can be generated, so nothing is kept.
struct NoTimetable;

impl TimetableJobs for NoTimetable {
    fn send<'a>(&'a self, _messages: &'a [TimetableMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

/// The dev trigger of the daily `timetable.catch_up` job: the Worker runs it in the 02:00 UTC tick of its one
/// cron trigger; here a timer sends the same messages.
fn spawn_catch_up(db: Db, queue: TimetableQueue) {
    let minutes = std::env::var("MANBITNA_CATCH_UP_MINUTES").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(1440);
    if minutes == 0 {
        return;
    }
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(std::time::Duration::from_secs(minutes * 60));
        timer.tick().await; // the first tick is immediate: skip it, the database was just seeded
        loop {
            timer.tick().await;
            match app::jobs::timetable_catch_up(&db, queue.as_ref()).await {
                Ok(sent) => println!("devserver: timetable.catch_up queued {sent} message(s)"),
                Err(e) => eprintln!("devserver: timetable.catch_up failed: {e}"),
            }
        }
    });
}

/// The demo's limits from the environment (feature 010; research R8).
#[cfg(feature = "demo")]
fn demo_settings() -> app::demo::Settings {
    let number = |name: &str, default: i32| {
        std::env::var(name).ok().and_then(|v| v.trim().parse::<i32>().ok()).filter(|v| *v > 0).unwrap_or(default)
    };
    let defaults = app::demo::Settings::default();
    app::demo::Settings {
        max_copies: number("MANBITNA_DEMO_MAX_COPIES", defaults.max_copies),
        copies_per_hour: number("MANBITNA_DEMO_COPIES_PER_HOUR", defaults.copies_per_hour),
    }
}

/// Puts the connection's address in the request, for the per-address limit: the devserver has no
/// `CF-Connecting-IP`.
#[cfg(feature = "demo")]
async fn demo_peer(
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<std::net::SocketAddr>,
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    request.extensions_mut().insert(app::demo::PeerAddress(peer.ip().to_string()));
    next.run(request).await
}

/// The dev timer of the cleanup job `demo.erase_expired`: the Worker runs it every cron tick (10
/// minutes); here a timer runs the same call (research R8).
#[cfg(feature = "demo")]
fn spawn_demo_cleanup(db: Db) {
    let seconds = std::env::var("MANBITNA_DEMO_CLEANUP_SECONDS").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(600);
    if seconds == 0 {
        return;
    }
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(std::time::Duration::from_secs(seconds));
        timer.tick().await;
        loop {
            timer.tick().await;
            match app::jobs::demo_erase_expired(&db).await {
                Ok(erased) if erased > 0 => println!("devserver: demo.erase_expired erased {erased} copies"),
                Ok(_) => {}
                Err(e) => eprintln!("devserver: demo.erase_expired failed: {e}"),
            }
        }
    });
}

/// School logos as files in a local directory: the devserver's stand-in for the Worker's R2 bucket
/// (`LogoStore`). The key is the file name; the content type is the extension's. Only keys made of
/// letters, digits, `.`, `-` and `_` are stored or read, so no key can leave the directory.
struct DirLogoStore(PathBuf);

impl DirLogoStore {
    fn path(&self, key: &str) -> Result<PathBuf, StoreError> {
        let plain = !key.is_empty()
            && key.len() <= 120
            && !key.starts_with('.')
            && key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        if plain { Ok(self.0.join(key)) } else { Err(StoreError(format!("not a plain object key: {key}"))) }
    }
}

fn content_type_of(key: &str) -> &'static str {
    match key.rsplit('.').next() {
        Some("jpg") => "image/jpeg",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

impl LogoStore for DirLogoStore {
    fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>, _content_type: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            let path = self.path(key)?;
            std::fs::create_dir_all(&self.0).map_err(|e| StoreError(e.to_string()))?;
            std::fs::write(path, bytes).map_err(|e| StoreError(e.to_string()))
        })
    }

    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>> {
        Box::pin(async move {
            match std::fs::read(self.path(key)?) {
                Ok(bytes) => Ok(Some(StoredObject { bytes, content_type: content_type_of(key).to_string() })),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(StoreError(e.to_string())),
            }
        })
    }

    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            match std::fs::remove_file(self.path(key)?) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(StoreError(e.to_string())),
            }
        })
    }
}

/// The directory of this run's logos. A fresh database starts with no logos, because its rows
/// point at none.
fn logo_dir(root: &Path, port: &str) -> PathBuf {
    let dir = std::env::var_os("MANBITNA_LOGO_DIR")
        .map_or_else(|| root.join("target/devserver-logos").join(port), PathBuf::from);
    if std::env::var("MANBITNA_FRESH_DATABASE").is_ok_and(|v| v == "1") {
        let _ = std::fs::remove_dir_all(&dir);
    }
    dir
}

/// The per-IP limit on sign-in code requests (feature 001 T083), in memory like the Worker's
/// `CODE_LIMITER` binding: `MANBITNA_CODE_LIMIT` requests per client per minute, 10 by default (the
/// binding of `wrangler.dev.jsonc`); `0` turns it off, which the end-to-end suites use because they
/// all come from one address.
fn code_limiter() -> Arc<dyn RateLimiter> {
    let limit = std::env::var("MANBITNA_CODE_LIMIT").ok().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(10);
    if limit == 0 {
        Arc::new(Unlimited)
    } else {
        Arc::new(MemoryRateLimiter::new(limit, 60_000, Config::default().now_ms))
    }
}

/// A fixed fictional value without `CHECK_IN_SECRET`, so that codes survive a restart.
fn check_in_secret() -> String {
    std::env::var("CHECK_IN_SECRET").unwrap_or_else(|_| "fictional-local-check-in-secret".into())
}

/// Printable documents on a developer machine (045): a local Chrome, `CHROME_BIN` or the usual paths.
/// Without one the person reads that printing is unavailable.
struct LocalChrome;

impl app::pdf::PdfRenderer for LocalChrome {
    fn render<'a>(&'a self, html: &'a str) -> BoxFuture<'a, Result<app::pdf::Rendered, app::pdf::PdfError>> {
        let html = html.to_owned();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || chrome_pdf(&html))
                .await
                .map_err(|e| app::pdf::PdfError::Failed(e.to_string()))?
        })
    }
}

fn pdf_renderer() -> Arc<dyn app::pdf::PdfRenderer> {
    if std::env::var("PDF_FAKE").is_ok_and(|v| v == "1") { Arc::new(app::pdf::FakePdf) } else { Arc::new(LocalChrome) }
}

fn chrome_pdf(html: &str) -> Result<app::pdf::Rendered, app::pdf::PdfError> {
    use app::pdf::PdfError;
    let chrome = std::env::var("CHROME_BIN").ok().or_else(|| {
        ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"]
            .into_iter()
            .find(|p| std::path::Path::new(p).exists())
            .map(String::from)
    });
    let Some(chrome) = chrome else { return Err(PdfError::Busy) };
    let started = std::time::Instant::now();
    let name = app::http::random_bytes::<8>().iter().map(|b| format!("{b:02x}")).collect::<String>();
    let dir = std::env::temp_dir().join(format!("manbitna-pdf-{name}"));
    let fail = |e: std::io::Error| PdfError::Failed(e.to_string());
    std::fs::create_dir(&dir).map_err(fail)?;
    let result = (|| {
        std::fs::write(dir.join("in.html"), html).map_err(fail)?;
        std::process::Command::new(chrome)
            .args(["--headless=new", "--disable-gpu", "--no-pdf-header-footer"])
            .arg(format!("--print-to-pdf={}", dir.join("out.pdf").display()))
            .arg(format!("file://{}", dir.join("in.html").display()))
            .output()
            .map_err(fail)?;
        std::fs::read(dir.join("out.pdf")).map_err(fail)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(app::pdf::Rendered { bytes: result?, browser_ms: started.elapsed().as_millis() as u32 })
}

#[cfg(feature = "demo")]
fn services(port: &str, db: Db, logos: PathBuf) -> Services {
    let pepper = std::env::var("OTP_PEPPER").unwrap_or_else(|_| {
        app::http::random_bytes::<16>().iter().map(|b| format!("{b:02x}")).collect()
    });
    // The services of a demo build send nothing: every message goes to the copy's demo mailbox
    // (feature 010 FR-012). `app::demo::mailer::outbound` is the one place its senders are chosen.
    let (mailer, invitations, inbox) = app::demo::mailer::outbound(db, Config::default().now_ms);
    Services {
        settings: Settings { app_origin: format!("http://localhost:{port}").into(), otp_pepper: pepper, check_in_secret: check_in_secret() },
        mailer,
        inbox: Some(inbox),
        invitations,
        profile_photos: Some(Arc::new(DirLogoStore(logos.join("profile-photos")))),
        logos: Arc::new(DirLogoStore(logos)),
        code_limiter: code_limiter(),
        background: Arc::new(app::services::Inline),
        pdf: pdf_renderer(),
    }
}

#[cfg(not(feature = "demo"))]
struct DevPush;

#[cfg(not(feature = "demo"))]
impl app::inbox::delivery::Push for DevPush {
    fn send<'a>(&'a self, _: &'a app::inbox::delivery::PushAlert<'_>) -> BoxFuture<'a, Result<(), app::mail::MailError>> {
        Box::pin(async {
            println!("devserver: simulated inbox push");
            Ok(())
        })
    }
}

#[cfg(not(feature = "demo"))]
fn services(port: &str, mailer: DevMailer, logos: PathBuf) -> Services {
    let pepper = std::env::var("OTP_PEPPER").unwrap_or_else(|_| {
        app::http::random_bytes::<16>()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    });
    Services {
        settings: Settings {
            app_origin: format!("http://localhost:{port}").into(),
            otp_pepper: pepper,
            check_in_secret: check_in_secret(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: Some(app::inbox::delivery::Outbound {
            push: Arc::new(DevPush),
            email: Arc::new(app::inbox::delivery::MailTransport(Arc::new(mailer.clone()))),
            releases: releases(),
            log: None,
        }),
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer)), Quota::default()),
        profile_photos: Some(Arc::new(DirLogoStore(logos.join("profile-photos")))),
        logos: Arc::new(DirLogoStore(logos)),
        code_limiter: code_limiter(),
        background: Arc::new(app::services::Inline),
        pdf: pdf_renderer(),
    }
}

/// The local pool, when `DATABASE_URL_APP` is set. A set but unusable URL is an error: someone asked
/// for a database.
async fn connect_pool(port: &str) -> Result<Option<deadpool_postgres::Pool>, String> {
    let fresh = std::env::var("MANBITNA_FRESH_DATABASE").is_ok_and(|v| v == "1");
    let url = if fresh {
        fresh_database(port).await?
    } else {
        match std::env::var("DATABASE_URL_APP") {
            Ok(url) => url,
            Err(_) => return Ok(None),
        }
    };
    let mut config = deadpool_postgres::Config::new();
    config.url = Some(url);
    config.pool = Some(deadpool_postgres::PoolConfig::new(8));
    let pool = config
        .create_pool(Some(deadpool_postgres::Runtime::Tokio1), tokio_postgres::NoTls)
        .map_err(|e| format!("DATABASE_URL_APP: {e}"))?;
    let client = pool
        .get()
        .await
        .map_err(|e| format!("cannot connect to DATABASE_URL_APP: {e}"))?;
    let who: String = client
        .query_one("SELECT current_user::text", &[])
        .await
        .map_err(|e| format!("DATABASE_URL_APP: {e}"))?
        .get(0);
    println!("devserver: database connected as {who}");
    Ok(Some(pool))
}

/// Creates `mb_dev_<port>` on the server of `DATABASE_URL_OWNER`, migrates and seeds it, and returns
/// the `manbitna_app` URL of it.
async fn fresh_database(port: &str) -> Result<String, String> {
    let owner_url = std::env::var("DATABASE_URL_OWNER")
        .map_err(|_| "MANBITNA_FRESH_DATABASE=1 needs DATABASE_URL_OWNER".to_string())?;
    let admin_config: tokio_postgres::Config = owner_url.parse().map_err(|e| format!("DATABASE_URL_OWNER: {e}"))?;
    let name = format!("mb_dev_{port}");
    let admin = migrate::connect_config(&admin_config).await.map_err(|e| e.to_string())?;
    // One statement per call: neither may run inside a transaction block.
    for statement in [format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"), format!("CREATE DATABASE {name}")] {
        admin
            .batch_execute(&statement)
            .await
            .map_err(|e| format!("{statement}: {e}"))?;
    }
    let mut owner_config = admin_config.clone();
    owner_config.dbname(&name);
    let mut owner = migrate::connect_config(&owner_config).await.map_err(|e| e.to_string())?;
    let demo = demo_mode()?;
    let migrations = migrate::load_set(&migrate::default_dir(), demo).map_err(|e| e.to_string())?;
    migrate::up(&mut owner, &migrations).await.map_err(|e| e.to_string())?;
    let host = admin_config
        .get_hosts()
        .iter()
        .find_map(|h| match h {
            tokio_postgres::config::Host::Tcp(h) => Some(h.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "localhost".to_string());
    let db_port = admin_config.get_ports().first().copied().unwrap_or(5432);
    let app_url = format!("postgres://manbitna_app@{host}:{db_port}/{name}");
    if demo {
        seed::demo::demo_template(&mut owner, &seed::demo::Options::default()).await.map_err(|e| e.to_string())?;
    } else {
        let options = seed::Options {
            timetable: true,
            attendance: true,
            app_url: Some(app_url.clone()),
            ..seed::Options::default()
        };
        seed::fixtures_with(&mut owner, &options).await.map_err(|e| e.to_string())?;
    }
    if demo {
        println!("devserver: fresh database {name} migrated with the demo set and the demo template written");
    } else {
        println!("devserver: fresh database {name} migrated and seeded");
        println!("devserver: seeded invitation links (fictional):");
        println!("  http://localhost:{port}/i/{}  (Salma, teacher, Sidr)", seed::ids::INVITATION_TOKEN_SIDR);
        println!("  http://localhost:{port}/i/{}  (Huda, administrator, Nour)", seed::ids::INVITATION_TOKEN_NOUR);
    }
    Ok(app_url)
}

/// In-process WebSocket hub for local dev and E2E testing (031 contracts/live.md).
/// Mirrors `SchoolLive` Durable Object semantics: generic refresh frames only, close 1008 on
/// unexpected client frames, and immediate close on session invalidation.
struct LocalLiveHub {
    tx: tokio::sync::broadcast::Sender<(app::jobs::Uuid, String, &'static str)>,
}

impl LocalLiveHub {
    fn new() -> Self {
        let (tx, _) = tokio::sync::broadcast::channel(256);
        Self { tx }
    }
}

impl app::conversations::LiveNotifier for LocalLiveHub {
    fn is_enabled(&self) -> bool {
        true
    }

    fn wake_memberships<'a>(
        &'a self,
        school_id: app::jobs::Uuid,
        membership_tags: &'a [String],
    ) -> app::http::BoxFuture<'a, ()> {
        let tags = membership_tags.to_vec();
        Box::pin(async move {
            for tag in tags {
                let _ = self.tx.send((school_id, tag, "refresh"));
            }
        })
    }

    fn invalidate_sessions<'a>(
        &'a self,
        school_id: app::jobs::Uuid,
        session_tags: &'a [String],
    ) -> app::http::BoxFuture<'a, ()> {
        let tags = session_tags.to_vec();
        Box::pin(async move {
            for tag in tags {
                let _ = self.tx.send((school_id, tag, "invalidate"));
            }
        })
    }
}

async fn live_ws(
    auth: app::auth::Auth,
    ws: axum::extract::ws::WebSocketUpgrade,
    axum::Extension(db): axum::Extension<Db>,
    axum::Extension(hub): axum::Extension<Arc<LocalLiveHub>>,
    services: Option<axum::Extension<app::services::Services>>,
) -> Result<axum::response::Response, app::http::Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role.as_str() == "student" {
        return Err(auth.problem(app::http::ProblemCode::NotFound));
    }
    let school_id = req.actor.school_id;
    let membership_id = req.actor.membership_id;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let secret = services
        .map(|s| s.0.settings.otp_pepper.clone())
        .unwrap_or_else(|| "dev-conversations-secret".to_string());
    let m_tag = app::conversations::live::membership_tag(&secret, school_id, membership_id);
    let mut rx = hub.tx.subscribe();

    Ok(ws
        .protocols([app::conversations::live::LIVE_SUBPROTOCOL])
        .on_upgrade(move |mut socket| async move {
            use axum::extract::ws::{CloseFrame, Message};
            if socket
                .send(Message::Text(app::conversations::live::FRAME_READY.into()))
                .await
                .is_err()
            {
                return;
            }
            loop {
                tokio::select! {
                    msg = rx.recv() => {
                        match msg {
                            Ok((sid, tag, kind)) if sid == school_id && tag == m_tag => {
                                if kind == "invalidate" {
                                    let _ = socket.send(Message::Close(Some(CloseFrame {
                                        code: 4401,
                                        reason: "session invalidated".into(),
                                    }))).await;
                                    break;
                                }
                                if socket.send(Message::Text(app::conversations::live::FRAME_REFRESH.into())).await.is_err() {
                                    break;
                                }
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                            _ => {}
                        }
                    }
                    incoming = socket.recv() => {
                        match incoming {
                            Some(Ok(Message::Ping(p))) => {
                                let _ = socket.send(Message::Pong(p)).await;
                            }
                            Some(Ok(Message::Pong(_))) => {}
                            Some(Ok(Message::Close(_))) | None => break,
                            // Reject any unexpected client application frame with close code 1008.
                            Some(Ok(_)) | Some(Err(_)) => {
                                let _ = socket.send(Message::Close(Some(CloseFrame {
                                    code: 1008,
                                    reason: "unexpected client frame".into(),
                                }))).await;
                                break;
                            }
                        }
                    }
                }
            }
        }))
}

/// 055 FR-013: what is released on this machine, from `RELEASE_OVERRIDES`; unknown when unset.
fn releases() -> &'static app::release::Releases {
    static RELEASES: std::sync::OnceLock<&'static app::release::Releases> = std::sync::OnceLock::new();
    RELEASES.get_or_init(|| std::env::var("RELEASE_OVERRIDES").map_or(&app::release::NONE, |text| app::release::Releases::overrides(&text)))
}

async fn serve(root: &Path) -> Result<(), String> {
    let config = Config {
        design_reference: true,
        releases: releases(),
        ..Config::default()
    };
    let port = std::env::var("MANBITNA_PORT").unwrap_or_else(|_| DEFAULT_PORT.to_string());
    #[cfg(not(feature = "demo"))]
    let mailer = DevMailer::stdout();
    #[cfg(not(feature = "demo"))]
    let outbox = mailer.clone();
    let demo = demo_mode()?;
    let pool = connect_pool(&port).await?;
    let db = pool.map(|pool| Db::new(PoolSource(pool)));
    #[cfg(feature = "demo")]
    if let Some(db) = &db {
        // A demo build refuses a database that holds a school that is neither the template nor a copy.
        app::demo::check_database(db).await?;
        spawn_demo_cleanup(db.clone());
    }
    let timetable: TimetableQueue = match &db {
        Some(db) => {
            let queue: TimetableQueue = Arc::new(InProcessTimetable(db.clone()));
            spawn_catch_up(db.clone(), queue.clone());
            queue
        }
        None => Arc::new(NoTimetable),
    };
    // Where this run's messages go: the dev mailer prints them (and `/dev/outbox` lists them); a demo
    // build has no dev mailer, its messages go to the demo mailbox (feature 010 FR-012).
    #[cfg(feature = "demo")]
    let services = services(
        &port,
        db.clone().ok_or_else(|| "the demo school needs a database: set DATABASE_URL_APP, or MANBITNA_FRESH_DATABASE=1 with DATABASE_URL_OWNER".to_string())?,
        logo_dir(root, &port),
    );
    #[cfg(not(feature = "demo"))]
    let services = services(&port, mailer, logo_dir(root, &port));
    let events: EventsQueue = match &db {
        Some(db) => {
            let queue: EventsQueue = Arc::new(InProcessEvents(db.clone(), services.clone()));
            spawn_outbox_sweep(db.clone(), queue.clone(), services.inbox.is_some());
            queue
        }
        None => Arc::new(app::jobs::UnavailableEvents),
    };
    let live_hub = Arc::new(LocalLiveHub::new());
    let live_handle = app::conversations::LiveHandle(live_hub.clone());
    let router = app::router(config)
        .route(
            "/api/v1/m/{membershipId}/conversations/live",
            axum::routing::get(live_ws),
        )
        .route(
            "/s/{slug}/{role}/conversations/live",
            axum::routing::get(live_ws),
        );
    #[cfg(not(feature = "demo"))]
    let router = router.route(
        "/dev/outbox",
        axum::routing::get(move || {
            let outbox = outbox.clone();
            async move {
                let list: Vec<serde_json::Value> = outbox
                    .outbox()
                    .iter()
                    .map(|e| serde_json::json!({ "to": e.to, "subject": e.subject, "text": e.text }))
                    .collect();
                (
                    [("content-type", "application/json"), ("cache-control", "no-store")],
                    serde_json::Value::Array(list).to_string(),
                )
            }
        }),
    );
    let asset_links = std::env::var("ANDROID_APP_CERT_SHA256")
        .map(|raw| app::web::well_known::AssetLinks::from_csv(&raw))
        .unwrap_or_default();
    let apple_app_ids = std::env::var("IOS_APP_IDS")
        .map(|raw| app::web::well_known::AppleAppIds::from_csv(&raw))
        .unwrap_or_default();
    // Static files first, then the app, as on the Worker: a path that is neither is the app's
    // not-found page.
    let static_files = ServeDir::new(root.join("static")).call_fallback_on_method_not_allowed(true).fallback(router.clone());
    let mut router = router
        .fallback_service(static_files)
        .layer(axum::middleware::map_response(revalidate_static))
        .layer(axum::Extension(services))
        .layer(axum::Extension(asset_links))
        .layer(axum::Extension(apple_app_ids))
        .layer(axum::Extension(timetable))
        .layer(axum::Extension(events))
        .layer(axum::Extension(live_hub))
        .layer(axum::Extension(live_handle))
        .layer(axum::middleware::from_fn(local_webkit_cookies));
    // 036: the store reviewer's sign-in, from `REVIEW_SIGN_IN`; never in the demo build.
    #[cfg(not(feature = "demo"))]
    if let Some(review) = std::env::var("REVIEW_SIGN_IN").ok().and_then(|raw| app::code::ReviewSignIn::parse(&raw)) {
        router = router.layer(axum::Extension(review));
    }
    match db {
        Some(db) => router = router.layer(axum::Extension(db)),
        None => println!("devserver: DATABASE_URL_APP is not set; running without a database"),
    }
    #[cfg(feature = "demo")]
    {
        router = router
            .layer(axum::Extension(demo_settings()))
            .layer(axum::middleware::from_fn(demo_peer));
    }
    let addr = listen_address(&port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("{addr}: {e} (is another server using the port? set MANBITNA_PORT)"))?;
    if demo {
        println!("devserver: the demo school is at http://localhost:{port}  (pick a role; every visitor has their own copy)");
    } else {
        println!("devserver: http://localhost:{port}  (design reference: http://localhost:{port}/design)");
    }
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .await
        .map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    let root = repo_root();
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        None => serve(&root).await,
        Some("snapshot") => match args.next() {
            Some(path) => snapshot(&root, Path::new(&path)),
            None => Err("usage: devserver snapshot <path>".to_string()),
        },
        Some(other) => Err(format!(
            "unknown command `{other}`\nusage: devserver [snapshot <path>]"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("devserver: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_http_webkit_needs_response_cookie_compatibility() {
        let mut headers = HeaderMap::new();
        assert!(!plain_http_webkit(&headers));
        for agent in [
            "Mozilla/5.0 AppleWebKit/605.1.15 Version/18.0 Safari/605.1.15",
            "Mozilla/5.0 AppleWebKit/605.1.15 Mobile/15E148",
        ] {
            headers.insert(header::USER_AGENT, HeaderValue::from_static(agent));
            assert!(plain_http_webkit(&headers), "{agent}");
            headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
            assert!(!plain_http_webkit(&headers), "{agent}");
            headers.remove("x-forwarded-proto");
        }
        for agent in [
            "Mozilla/5.0 AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36",
            "Mozilla/5.0 AppleWebKit/537.36 Chromium/131.0.0.0",
            "Mozilla/5.0 AppleWebKit/537.36 Edg/131.0.0.0",
            "Mozilla/5.0 Firefox/132.0",
        ] {
            headers.insert(header::USER_AGENT, HeaderValue::from_static(agent));
            assert!(!plain_http_webkit(&headers), "{agent}");
        }
    }

    #[test]
    fn local_session_names_are_restored_without_rewriting_cookie_values() {
        let mut headers = HeaderMap::new();
        headers.append(header::COOKIE, HeaderValue::from_static("other=mb_session=untouched"));
        headers.append(header::COOKIE, HeaderValue::from_static("mb_demo=visit; mb_session=local"));
        restore_session_cookie(&mut headers, false);
        let cookies: Vec<_> = headers.get_all(header::COOKIE).iter().map(|value| value.to_str().unwrap()).collect();
        assert_eq!(cookies, ["other=mb_session=untouched", "mb_demo=visit; __Host-mb_session=local"]);

        headers.insert(header::COOKIE, HeaderValue::from_static("__Host-mb_session=native; mb_session=local"));
        restore_session_cookie(&mut headers, false);
        assert_eq!(headers[header::COOKIE], "__Host-mb_session=native; mb_session=local");

        headers.insert(header::COOKIE, HeaderValue::from_static("__Host-mb_session=native; mb_demo=visit"));
        restore_session_cookie(&mut headers, true);
        assert_eq!(headers[header::COOKIE], "__Host-mb_session=native; mb_demo=visit");

        headers.insert(header::COOKIE, HeaderValue::from_static("mb_session=webkit; mb_demo=visit"));
        restore_session_cookie(&mut headers, true);
        assert_eq!(headers[header::COOKIE], "__Host-mb_session=webkit; mb_demo=visit");
    }

    #[test]
    fn webkit_keeps_every_cookie_and_attribute_except_the_secure_flag() {
        let mut headers = HeaderMap::new();
        for cookie in [
            "__Host-mb_session=token; HttpOnly; Secure; SameSite=Lax; Path=/",
            "mb_demo=visit; secure; HttpOnly; Path=/",
            "mb_inbox_resume=resume; Path=/; sEcUrE; SameSite=Lax",
            "__Host-mb_session=; Max-Age=0; Secure; Path=/",
            "other=Secure; Securely=kept; Path=/",
        ] {
            headers.append(header::SET_COOKIE, HeaderValue::from_static(cookie));
        }
        headers.insert("x-cookie-note", HeaderValue::from_static("; Secure"));
        webkit_response_cookies(&mut headers);
        let cookies: Vec<_> = headers.get_all(header::SET_COOKIE).iter().map(|value| value.to_str().unwrap()).collect();
        assert_eq!(cookies, [
            "mb_session=token; HttpOnly; SameSite=Lax; Path=/",
            "mb_demo=visit; HttpOnly; Path=/",
            "mb_inbox_resume=resume; Path=/; SameSite=Lax",
            "mb_session=; Max-Age=0; Path=/",
            "other=Secure; Securely=kept; Path=/",
        ]);
        assert_eq!(headers["x-cookie-note"], "; Secure");
    }
}
