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
//! this console (the dev mailer; invitations skip the queue and the daily quota), logos stay in
//! memory, and sign-in codes are not rate limited. `OTP_PEPPER` comes from the environment; without
//! it a random one lives for this run.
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
//! Static files are served at the site root (`/css/tokens.css`, `/fonts/…`, `/icons.svg`), the
//! same URLs Workers Static Assets serves from `static/` in production. Run it from the
//! repository root, or set `MANBITNA_ROOT`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use std::sync::Arc;

use app::Config;
use app::design::SnapshotAssets;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};
use app::services::{MemoryLogoStore, Services, Settings, Unlimited};
use base64::Engine as _;
use tower_http::services::ServeDir;

/// Default listen address; `MANBITNA_PORT` overrides the port (parallel checkouts, tests).
const DEFAULT_PORT: &str = "8787";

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
        readex_woff2_b64: b64("static/fonts/readex-pro.woff2")?,
        rubik_woff2_b64: b64("static/fonts/rubik.woff2")?,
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

/// Sends invitations at once through the dev mailer: no queue, no quota.
struct InlineQueue(DevMailer);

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

fn services(port: &str, mailer: DevMailer) -> Services {
    let pepper = std::env::var("OTP_PEPPER").unwrap_or_else(|_| {
        app::http::random_bytes::<16>()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    });
    Services {
        settings: Settings {
            app_origin: format!("http://localhost:{port}"),
            otp_pepper: pepper,
        },
        mailer: Arc::new(mailer.clone()),
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer)), Quota::default()),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(app::services::Inline),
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
    let migrations = migrate::load(&migrate::default_dir()).map_err(|e| e.to_string())?;
    migrate::up(&mut owner, &migrations).await.map_err(|e| e.to_string())?;
    seed::fixtures(&mut owner).await.map_err(|e| e.to_string())?;
    let host = admin_config
        .get_hosts()
        .iter()
        .find_map(|h| match h {
            tokio_postgres::config::Host::Tcp(h) => Some(h.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "localhost".to_string());
    let db_port = admin_config.get_ports().first().copied().unwrap_or(5432);
    println!("devserver: fresh database {name} migrated and seeded");
    println!("devserver: seeded invitation links (fictional):");
    println!("  http://localhost:{port}/i/{}  (Salma, teacher, Sidr)", seed::ids::INVITATION_TOKEN_SIDR);
    println!("  http://localhost:{port}/i/{}  (Huda, administrator, Nour)", seed::ids::INVITATION_TOKEN_NOUR);
    Ok(format!("postgres://manbitna_app@{host}:{db_port}/{name}"))
}

async fn serve(root: &Path) -> Result<(), String> {
    let config = Config {
        design_reference: true,
        ..Config::default()
    };
    let port = std::env::var("MANBITNA_PORT").unwrap_or_else(|_| DEFAULT_PORT.to_string());
    let mailer = DevMailer::stdout();
    let outbox = mailer.clone();
    let mut router = app::router(config)
        .route(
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
        )
        .fallback_service(ServeDir::new(root.join("static")))
        .layer(axum::Extension(services(&port, mailer)));
    match connect_pool(&port).await? {
        Some(pool) => router = router.layer(axum::Extension(Db::new(PoolSource(pool)))),
        None => println!("devserver: DATABASE_URL_APP is not set; running without a database"),
    }
    let addr = format!("127.0.0.1:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("{addr}: {e}"))?;
    println!("devserver: http://localhost:{port}  (design reference: http://localhost:{port}/design)");
    axum::serve(listener, router)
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
