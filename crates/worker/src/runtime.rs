//! Building the app's inputs from the Worker's `Env`: the per-request database handle, the
//! services, the router and the clock.

use std::cell::OnceCell;
use std::sync::Arc;

use app::http::{BoxFuture, Db};
use app::jobs::{EventsQueue, TimetableQueue};
use app::mail::{
    DEFAULT_FROM, DevMailer, InvitationSender, Mailer, Quota, ResendMailer,
};
use app::services::{Services, Settings};
use app::Config;
use axum::Router;
use db::tokio_postgres::{self, Client, NoTls};
use worker::send::SendFuture;
use worker::{Env, Hyperdrive};

#[cfg(not(feature = "demo"))]
use crate::adapters::QueueProducer;
use crate::adapters::{FetchClient, R2Logos};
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

/// The producer side of `EVENTS_QUEUE` (feature 004): the events of the outbox, after commit and from the sweep.
pub fn events_queue(env: &Env) -> worker::Result<EventsQueue> {
    Ok(Arc::new(crate::events::EventsProducer::new(env.queue(crate::events::BINDING)?)))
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

/// The demo deployment sends nothing (feature 010 FR-012, research R6): it has no email queue and no
/// email secret. Invitations and codes are rendered and printed to the Worker's console by the dev
/// mailer; the demo mailbox (user story 4) replaces this with the copy's own mailbox.
#[cfg(feature = "demo")]
struct ConsoleQueue(DevMailer);

#[cfg(feature = "demo")]
impl app::mail::EmailQueue for ConsoleQueue {
    fn enqueue<'a>(
        &'a self,
        message: &'a app::mail::QueuedInvitation,
        _delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), app::mail::QueueError>> {
        Box::pin(async move {
            let email = app::mail::render_invitation(&message.to, &message.content, Some(message.invitation_id.to_string()))
                .map_err(|e| app::mail::QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| app::mail::QueueError(e.to_string()))
        })
    }
}

/// The demo's limits from the Worker's variables (`DEMO_MAX_COPIES`, `DEMO_COPIES_PER_HOUR`).
#[cfg(feature = "demo")]
pub fn demo_settings(env: &Env) -> app::demo::Settings {
    let defaults = app::demo::Settings::default();
    let number = |name: &str, default: i32| {
        setting(env, name).ok().and_then(|v| v.trim().parse::<i32>().ok()).filter(|v| *v > 0).unwrap_or(default)
    };
    app::demo::Settings {
        max_copies: number("DEMO_MAX_COPIES", defaults.max_copies),
        copies_per_hour: number("DEMO_COPIES_PER_HOUR", defaults.copies_per_hour),
    }
}

/// Everything handlers need besides the database. A demo build has no email queue or provider
/// secret: its mailer is the console one (feature 010).
#[cfg(feature = "demo")]
pub fn services(env: &Env, ctx: Arc<worker::Context>) -> worker::Result<Services> {
    let mailer = DevMailer::new(|line| worker::console_log!("{}", line));
    Ok(Services {
        settings: Settings {
            app_origin: setting(env, "APP_ORIGIN")?,
            otp_pepper: setting(env, "OTP_PEPPER")?,
        },
        mailer: Arc::new(mailer.clone()),
        invitations: InvitationSender::new(Arc::new(ConsoleQueue(mailer)), Quota::default()),
        logos: Arc::new(R2Logos::new(env.bucket("LOGOS")?)),
        code_limiter: Arc::new(BindingLimiter::new(env.rate_limiter("CODE_LIMITER")?)),
        background: Arc::new(crate::adapters::WaitUntil::new(ctx)),
    })
}

/// Everything handlers need besides the database.
#[cfg(not(feature = "demo"))]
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
    /// Whether the demo database has passed the startup guard in this isolate.
    #[cfg(feature = "demo")]
    static DEMO_CHECKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The startup guard of a demo Worker: the database holds only the demo template and its copies
/// (research R1). Checked once per isolate; a failure is retried on the next request.
#[cfg(feature = "demo")]
pub async fn demo_guard(db: &Db) -> Result<(), String> {
    if DEMO_CHECKED.with(|c| c.get()) {
        return Ok(());
    }
    app::demo::check_database(db).await?;
    DEMO_CHECKED.with(|c| c.set(true));
    Ok(())
}

/// The router, built once per isolate: the environment does not change while it lives.
pub fn router(env: &Env) -> Router {
    ROUTER.with(|cell| cell.get_or_init(|| app::router(config(env))).clone())
}
