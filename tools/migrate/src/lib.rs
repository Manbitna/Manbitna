//! Forward-only SQL migration runner (feature 001 T013, research R13).
//!
//! Plain SQL files `migrations/NNNN_name.sql` are applied in version order, each in its own
//! transaction together with its row in `schema_migrations`. A file that was applied is never run
//! again; if its content later changes (checksum), or a file that was applied disappears, or a new
//! file has a lower version than one already applied, the run stops with an error. There is no
//! "down": history is forward-only.
//!
//! Why not `refinery` (named in research R13): it requires `V1__name.sql` file names, while
//! tasks.md fixes the names (`0001_roles_and_helpers.sql` ...). A runner this small is easier than
//! renaming.
//!
//! Demo databases (feature 010 T002, research R1) also take the files of `migrations/demo/`, named
//! `D001_name.sql`, after the product ones. They are recorded in the same ledger with the version
//! `DEMO_BASE + n` and the name `demo/name`, and are checked on their own: a product migration that
//! comes later never meets "older than the newest applied" because of a demo one. A run without the
//! demo set never reads that folder and never complains about the demo rows of the ledger.
//!
//! The same code serves the `migrate` binary, `seed` and the access-test harness.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio_postgres::{Client, Config, NoTls};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Constant key of the advisory lock that serialises concurrent runs.
const LOCK_KEY: i64 = 0x4d42_4d49_4752_0001;

/// The first version of the demo set: `D001` is recorded as `DEMO_BASE + 1`.
pub const DEMO_BASE: i32 = 1_000_000;

/// One migration file.
#[derive(Clone, Debug)]
pub struct Migration {
    pub version: i32,
    pub name: String,
    pub sql: String,
    pub checksum: String,
}

impl Migration {
    /// Whether this file belongs to the demo set.
    pub fn is_demo(&self) -> bool {
        self.version >= DEMO_BASE
    }

    /// The name as messages and `status` show it: `0027_name`, or `demo/D001_name`.
    pub fn label(&self) -> String {
        label(self.version, &self.name)
    }
}

/// `0027_name` for a product migration, `demo/D001_name` for a demo one.
fn label(version: i32, name: &str) -> String {
    if version >= DEMO_BASE {
        format!("demo/D{:03}_{}", version - DEMO_BASE, name.strip_prefix("demo/").unwrap_or(name))
    } else {
        format!("{version:04}_{name}")
    }
}

/// The `migrations/` directory of this repository (works from anywhere inside it, or from a
/// prebuilt binary when `MANBITNA_ROOT` points to the repository root).
pub fn default_dir() -> PathBuf {
    if let Some(root) = std::env::var_os("MANBITNA_ROOT").filter(|v| !v.is_empty()) {
        return PathBuf::from(root).join("migrations");
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations")
}

/// The `migrations/demo/` directory: only demo databases receive it (`migrate up --demo`).
pub fn default_demo_dir() -> PathBuf {
    default_dir().join("demo")
}

/// Reads and orders the product migration files of a directory (`NNNN_name.sql`). Sub-folders,
/// the demo one among them, are not read.
pub fn load(dir: &Path) -> Result<Vec<Migration>> {
    load_files(dir, false)
}

/// Reads and orders the demo migration files of a directory (`D001_name.sql`).
pub fn load_demo(dir: &Path) -> Result<Vec<Migration>> {
    load_files(dir, true)
}

/// The product migrations of `dir`, then, when `demo` is true, those of `dir/demo`, in the order to
/// apply them.
pub fn load_set(dir: &Path, demo: bool) -> Result<Vec<Migration>> {
    let mut all = load(dir)?;
    if demo {
        all.extend(load_demo(&dir.join("demo"))?);
    }
    Ok(all)
}

fn load_files(dir: &Path, demo: bool) -> Result<Vec<Migration>> {
    let mut found: BTreeMap<i32, Migration> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sql") {
            continue;
        }
        let file = path.file_stem().and_then(|f| f.to_str()).unwrap_or_default();
        let shape = if demo { "D001_name.sql" } else { "NNNN_name.sql" };
        let Some((number, name)) = file.split_once('_') else {
            return Err(format!("{}: expected {shape}", path.display()).into());
        };
        let digits = if demo {
            number.strip_prefix('D').ok_or_else(|| format!("{}: expected {shape}", path.display()))?
        } else {
            number
        };
        let version: i32 = digits
            .parse()
            .map_err(|_| format!("{}: the version `{number}` is not a number", path.display()))?;
        let (version, name) = if demo {
            (DEMO_BASE + version, format!("demo/{name}"))
        } else {
            (version, name.to_string())
        };
        let sql = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let checksum = Sha256::digest(sql.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let migration = Migration {
            version,
            name,
            sql,
            checksum,
        };
        if found.insert(version, migration).is_some() {
            return Err(format!("two migration files have version {version}").into());
        }
    }
    Ok(found.into_values().collect())
}

/// Connects with TLS when the server offers it (Neon requires it: `sslmode=require`) and plain
/// otherwise, as `sslmode` in the URL says. The connection task is spawned on the current runtime.
pub async fn connect(url: &str) -> Result<Client> {
    let config: Config = url
        .parse()
        .map_err(|e| format!("not a valid PostgreSQL URL: {e}"))?;
    connect_config(&config).await
}

pub async fn connect_config(config: &Config) -> Result<Client> {
    if config.get_ssl_mode() == tokio_postgres::config::SslMode::Disable {
        let (client, connection) = config.connect(NoTls).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        return Ok(client);
    }
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls_config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let tls = tokio_postgres_rustls::MakeRustlsConnect::new(tls_config);
    let (client, connection) = config.connect(tls).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

/// What a run did.
#[derive(Debug, Default)]
pub struct Report {
    pub applied: Vec<String>,
    pub already_applied: usize,
}

struct Applied {
    name: String,
    checksum: String,
}

async fn applied_versions(client: &Client) -> Result<BTreeMap<i32, Applied>> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS public.schema_migrations (
                 version    integer PRIMARY KEY,
                 name       text NOT NULL,
                 checksum   text NOT NULL,
                 applied_at timestamptz NOT NULL DEFAULT now()
             )",
        )
        .await?;
    let rows = client
        .query("SELECT version, name, checksum FROM public.schema_migrations", &[])
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get::<_, i32>(0),
                Applied {
                    name: r.get(1),
                    checksum: r.get(2),
                },
            )
        })
        .collect())
}

/// Applies every pending migration. Running it again when nothing is pending changes nothing.
pub async fn up(client: &mut Client, migrations: &[Migration]) -> Result<Report> {
    client
        .execute("SELECT pg_advisory_lock($1)", &[&LOCK_KEY])
        .await?;
    let result = run(client, migrations).await;
    let _ = client
        .execute("SELECT pg_advisory_unlock($1)", &[&LOCK_KEY])
        .await;
    result
}

async fn run(client: &mut Client, migrations: &[Migration]) -> Result<Report> {
    let mut applied = applied_versions(client).await?;
    // A run without the demo set does not read, and does not judge, the demo rows of the ledger.
    let with_demo = migrations.iter().any(Migration::is_demo);
    if !with_demo {
        applied.retain(|version, _| *version < DEMO_BASE);
    }
    for (version, done) in &applied {
        match migrations.iter().find(|m| m.version == *version) {
            None => {
                return Err(format!(
                    "migration {} was applied but its file is missing",
                    label(*version, &done.name)
                )
                .into());
            }
            Some(m) if m.checksum != done.checksum => {
                return Err(format!(
                    "migration {} changed after it was applied (checksum mismatch); \
                     migrations are forward-only: add a new file instead",
                    m.label()
                )
                .into());
            }
            Some(_) => {}
        }
    }
    // The product set and the demo set each have their own "newest applied".
    let newest_of = |demo: bool| {
        applied.keys().rfind(|v| (**v >= DEMO_BASE) == demo).copied().unwrap_or(0)
    };
    let (newest_product, newest_demo) = (newest_of(false), newest_of(true));
    let mut report = Report {
        already_applied: applied.len(),
        ..Report::default()
    };
    for m in migrations.iter().filter(|m| !applied.contains_key(&m.version)) {
        let newest_applied = if m.is_demo() { newest_demo } else { newest_product };
        if m.version < newest_applied {
            return Err(format!(
                "migration {} is older than the newest applied migration ({})",
                m.label(),
                label(newest_applied, "")
            )
            .into());
        }
        let tx = client.transaction().await?;
        tx.batch_execute(&m.sql)
            .await
            .map_err(|e| format!("{}: {}", m.label(), describe(&e)))?;
        tx.execute(
            "INSERT INTO public.schema_migrations (version, name, checksum) VALUES ($1, $2, $3)",
            &[&m.version, &m.name, &m.checksum],
        )
        .await?;
        tx.commit().await?;
        report.applied.push(m.label());
    }
    Ok(report)
}

/// The server's message with its detail and position, which `Display` of the error hides.
fn describe(e: &tokio_postgres::Error) -> String {
    match e.as_db_error() {
        Some(db) => {
            let mut s = format!("{} ({})", db.message(), db.code().code());
            if let Some(detail) = db.detail() {
                s.push_str(&format!(": {detail}"));
            }
            if let Some(wher) = db.where_() {
                s.push_str(&format!(" [{wher}]"));
            }
            s
        }
        None => e.to_string(),
    }
}

/// Applied and pending migrations, for `migrate status`: the product ones, then the demo ones.
pub async fn status(client: &Client, migrations: &[Migration]) -> Result<Vec<(String, bool)>> {
    let applied = applied_versions(client).await?;
    Ok(migrations
        .iter()
        .map(|m| (m.label(), applied.contains_key(&m.version)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("migrate-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_product_load_never_reads_the_demo_folder() {
        let dir = temp_dir("product");
        std::fs::write(dir.join("0001_first.sql"), "SELECT 1;").unwrap();
        std::fs::create_dir_all(dir.join("demo")).unwrap();
        std::fs::write(dir.join("demo").join("D001_demo.sql"), "SELECT 2;").unwrap();
        let product = load(&dir).unwrap();
        assert_eq!(product.len(), 1);
        assert_eq!(product[0].label(), "0001_first");
        assert!(!product[0].is_demo());
        assert_eq!(load_set(&dir, false).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_demo_load_follows_the_product_files_and_names_them_with_a_prefix() {
        let dir = temp_dir("demo");
        std::fs::write(dir.join("0001_first.sql"), "SELECT 1;").unwrap();
        std::fs::write(dir.join("0002_second.sql"), "SELECT 1;").unwrap();
        std::fs::create_dir_all(dir.join("demo")).unwrap();
        std::fs::write(dir.join("demo").join("D001_demo.sql"), "SELECT 2;").unwrap();
        let all = load_set(&dir, true).unwrap();
        let labels: Vec<String> = all.iter().map(Migration::label).collect();
        assert_eq!(labels, ["0001_first", "0002_second", "demo/D001_demo"]);
        assert_eq!(all[2].version, DEMO_BASE + 1);
        assert_eq!(all[2].name, "demo/demo");
        assert!(all[2].is_demo());
        let versions: Vec<i32> = all.iter().map(|m| m.version).collect();
        assert!(versions.windows(2).all(|w| w[0] < w[1]), "ordered: product first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn demo_files_need_the_d_prefix_and_product_files_do_not_take_it() {
        let dir = temp_dir("shape");
        std::fs::write(dir.join("0001_first.sql"), "SELECT 1;").unwrap();
        assert!(load_demo(&dir).is_err(), "0001 is not a demo name");
        std::fs::remove_file(dir.join("0001_first.sql")).unwrap();
        std::fs::write(dir.join("D001_demo.sql"), "SELECT 1;").unwrap();
        assert!(load(&dir).is_err(), "D001 is not a product name");
        assert_eq!(load_demo(&dir).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn labels_read_like_the_file_names() {
        assert_eq!(label(27, "school_maintenance"), "0027_school_maintenance");
        assert_eq!(label(DEMO_BASE + 12, "demo/more"), "demo/D012_more");
    }
}
