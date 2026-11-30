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
//! The same code serves the `migrate` binary, `seed` and the access-test harness.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio_postgres::{Client, Config, NoTls};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Constant key of the advisory lock that serialises concurrent runs.
const LOCK_KEY: i64 = 0x4d42_4d49_4752_0001;

/// One migration file.
#[derive(Clone, Debug)]
pub struct Migration {
    pub version: i32,
    pub name: String,
    pub sql: String,
    pub checksum: String,
}

/// The `migrations/` directory of this repository (works from anywhere inside it).
pub fn default_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations")
}

/// Reads and orders the migration files of a directory.
pub fn load(dir: &Path) -> Result<Vec<Migration>> {
    let mut found: BTreeMap<i32, Migration> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sql") {
            continue;
        }
        let file = path.file_stem().and_then(|f| f.to_str()).unwrap_or_default();
        let Some((number, name)) = file.split_once('_') else {
            return Err(format!("{}: expected NNNN_name.sql", path.display()).into());
        };
        let version: i32 = number
            .parse()
            .map_err(|_| format!("{}: the version `{number}` is not a number", path.display()))?;
        let sql = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let checksum = Sha256::digest(sql.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let migration = Migration {
            version,
            name: name.to_string(),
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
    let applied = applied_versions(client).await?;
    for (version, done) in &applied {
        match migrations.iter().find(|m| m.version == *version) {
            None => {
                return Err(format!(
                    "migration {version:04}_{} was applied but its file is missing",
                    done.name
                )
                .into());
            }
            Some(m) if m.checksum != done.checksum => {
                return Err(format!(
                    "migration {version:04}_{} changed after it was applied (checksum mismatch); \
                     migrations are forward-only: add a new file instead",
                    done.name
                )
                .into());
            }
            Some(_) => {}
        }
    }
    let newest_applied = applied.keys().next_back().copied().unwrap_or(0);
    let mut report = Report {
        already_applied: applied.len(),
        ..Report::default()
    };
    for m in migrations.iter().filter(|m| !applied.contains_key(&m.version)) {
        if m.version < newest_applied {
            return Err(format!(
                "migration {:04}_{} is older than the newest applied migration ({newest_applied:04})",
                m.version, m.name
            )
            .into());
        }
        let tx = client.transaction().await?;
        tx.batch_execute(&m.sql)
            .await
            .map_err(|e| format!("{:04}_{}: {}", m.version, m.name, describe(&e)))?;
        tx.execute(
            "INSERT INTO public.schema_migrations (version, name, checksum) VALUES ($1, $2, $3)",
            &[&m.version, &m.name, &m.checksum],
        )
        .await?;
        tx.commit().await?;
        report.applied.push(format!("{:04}_{}", m.version, m.name));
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

/// Applied and pending migrations, for `migrate status`.
pub async fn status(client: &Client, migrations: &[Migration]) -> Result<Vec<(String, bool)>> {
    let applied = applied_versions(client).await?;
    Ok(migrations
        .iter()
        .map(|m| {
            (
                format!("{:04}_{}", m.version, m.name),
                applied.contains_key(&m.version),
            )
        })
        .collect())
}
