//! Building the app's inputs from the Worker's `Env`: the per-request database handle, the
//! services, the router and the clock.

use std::cell::OnceCell;
use std::sync::Arc;

use app::http::{BoxFuture, Db};
use app::jobs::TimetableQueue;
use app::mail::{
    DEFAULT_FROM, DevMailer, InvitationSender, Mailer, Quota, ResendMailer,
};
use app::services::{Services, Settings};
use app::Config;
use axum::Router;
use db::tokio_postgres::{self, Client, NoTls};
use worker::send::SendFuture;
use worker::{Env, Hyperdrive};

use crate::adapters::{FetchClient, QueueProducer, R2Logos};
use crate::limits::BindingLimiter;

/// Unix milliseconds from the platform clock (`Date.now()`).
pub fn now_ms() -> u64 {
    worker::Date::now().as_millis()
}

/// A secret or variable by name. `.dev.vars` entries and deployed secrets are both strings on
/// `env`; a missing one is an error naming it, never its value.
fn setting(env: &Env, name: &str) -> worker::Result<String> {
    env.secret(name)
        .map(|s| s.to_string())
        .or_else(|_| env.var(name).map(|v| v.to_string()))
}

/// A Hyperdrive connection to PostgreSQL: the binding's socket carries the (already TLS-terminated)
/// wire protocol, so the client uses `NoTls` (research R1). The connection future is driven in the
/// background for as long as the client lives.
async fn connect(hyperdrive: Hyperdrive) -> db::Result<Client> {
    let socket = hyperdrive
        .connect()
        .map_err(|e| db::Error::Data(format!("hyperdrive socket: {e}")))?;
    let mut config = tokio_postgres::Config::new();
    config
        .host(hyperdrive.host())
        .port(hyperdrive.port())
        .user(hyperdrive.user())
        .password(hyperdrive.password())
        .dbname(hyperdrive.database());
    let (client, connection) = config.connect_raw(socket, NoTls).await?;
    worker::wasm_bindgen_futures::spawn_local(async move {
        // The end of the connection is the end of the request; its error shows up as the failure
        // of whichever query was running.
        let _ = connection.await;
    });
    Ok(client)
}

/// The request's database handle. The Hyperdrive connection opens when a handler first asks for
/// it, so pages that need no database cost no connection.
pub fn db(env: &Env) -> worker::Result<Db> {
    let hyperdrive = env.hyperdrive("DB")?;
    Ok(Db::single(move || -> BoxFuture<'static, db::Result<Client>> {
        Box::pin(SendFuture::new(connect(hyperdrive)))
    }))
}

/// The producer side of `TIMETABLE_QUEUE`, which publish and the daily catch-up send through.
pub fn timetable_queue(env: &Env) -> worker::Result<TimetableQueue> {
    Ok(Arc::new(crate::queue::TimetableProducer::new(env.queue(crate::queue::BINDING)?)))
}

/// The mailer: `EMAIL_API_KEY=dev` prints to the Worker's console, anything else is a Resend key.
pub fn mailer(env: &Env) -> worker::Result<Arc<dyn Mailer>> {
    let key = setting(env, "EMAIL_API_KEY")?;
    if key == "dev" {
        return Ok(Arc::new(DevMailer::new(|line| worker::console_log!("{}", line))));
    }
    Ok(Arc::new(ResendMailer::new(
        Arc::new(FetchClient),
        key,
        DEFAULT_FROM,
    )))
}

/// Everything handlers need besides the database.
pub fn services(env: &Env, ctx: Arc<worker::Context>) -> worker::Result<Services> {
    Ok(Services {
        settings: Settings {
            app_origin: setting(env, "APP_ORIGIN")?,
            otp_pepper: setting(env, "OTP_PEPPER")?,
        },
        mailer: mailer(env)?,
        invitations: InvitationSender::new(
            Arc::new(QueueProducer::new(env.queue("EMAIL_QUEUE")?)),
            Quota::default(),
        ),
        logos: Arc::new(R2Logos::new(env.bucket("LOGOS")?)),
        code_limiter: Arc::new(BindingLimiter::new(env.rate_limiter("CODE_LIMITER")?)),
        background: Arc::new(crate::adapters::WaitUntil::new(ctx)),
    })
}

/// The router configuration. `/design` is served outside production: `ENVIRONMENT` is `staging`
/// (or `dev`); it stays off when the variable is absent (render-wrangler.sh sets it on deploy).
pub fn config(env: &Env) -> Config {
    let environment = setting(env, "ENVIRONMENT").unwrap_or_default();
    Config {
        design_reference: matches!(environment.as_str(), "staging" | "dev"),
        now_ms,
        ..Config::default()
    }
}

thread_local! {
    static ROUTER: OnceCell<Router> = const { OnceCell::new() };
}

/// The router, built once per isolate: the environment does not change while it lives.
pub fn router(env: &Env) -> Router {
    ROUTER.with(|cell| cell.get_or_init(|| app::router(config(env))).clone())
}
