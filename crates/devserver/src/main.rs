//! Development server (feature 009 T007, T030).
//!
//! ```text
//! devserver                      serve the app Router and static/ on http://localhost:8787
//!                                (set MB_PORT to use another port, e.g. for parallel test runs)
//! devserver snapshot <path>      write the self-contained /design snapshot to <path>
//! ```
//!
//! With `DATABASE_URL_APP` set (a `postgres://` URL of the `manbitna_app` role, for example
//! `postgres://manbitna_app@localhost/manbitna`), the server connects a local pool
//! (deadpool-postgres) and adds it to the router as `Extension<deadpool_postgres::Pool>`: the
//! devserver's counterpart of the Worker's per-request Hyperdrive connection (feature 001 T031).
//! Without it, nothing needs a database and `/design` is served as before.
//!
//! Static files are served at the site root (`/css/tokens.css`, `/fonts/…`, `/icons.svg`), the
//! same URLs Workers Static Assets serves from `static/` in production. Run it from the
//! repository root, or set `MANBITNA_ROOT`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use app::Config;
use app::design::SnapshotAssets;
use base64::Engine as _;
use tower_http::services::ServeDir;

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

/// The local pool, when `DATABASE_URL_APP` is set. A set but unusable URL is an error: someone asked
/// for a database.
async fn connect_pool() -> Result<Option<deadpool_postgres::Pool>, String> {
    let Ok(url) = std::env::var("DATABASE_URL_APP") else {
        return Ok(None);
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

async fn serve(root: &Path) -> Result<(), String> {
    let config = Config {
        design_reference: true,
        ..Config::default()
    };
    let mut router = app::router(config).fallback_service(ServeDir::new(root.join("static")));
    match connect_pool().await? {
        Some(pool) => router = router.layer(axum::Extension(pool)),
        None => println!("devserver: DATABASE_URL_APP is not set; running without a database"),
    }
    let port = std::env::var("MB_PORT").unwrap_or_else(|_| DEFAULT_PORT.to_string());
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
