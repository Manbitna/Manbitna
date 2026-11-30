//! Development server (feature 009 T007, T030).
//!
//! ```text
//! devserver                      serve the app Router and static/ on http://localhost:8787
//! devserver snapshot <path>      write the self-contained /design snapshot to <path>
//! ```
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

const ADDR: &str = "127.0.0.1:8787";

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

async fn serve(root: &Path) -> Result<(), String> {
    let config = Config {
        design_reference: true,
        ..Config::default()
    };
    let router = app::router(config).fallback_service(ServeDir::new(root.join("static")));
    let listener = tokio::net::TcpListener::bind(ADDR)
        .await
        .map_err(|e| format!("{ADDR}: {e}"))?;
    println!("devserver: http://localhost:8787  (design reference: http://localhost:8787/design)");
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
