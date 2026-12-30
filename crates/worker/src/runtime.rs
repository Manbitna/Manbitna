//! Building the app's inputs from the Worker's `Env`: the per-request database handle, the
//! services, the router and the clock.

use std::cell::OnceCell;
use std::sync::Arc;

use app::Config;
use app::http::{BoxFuture, Db};
use app::jobs::{EventsQueue, TimetableQueue, UsageSource};
#[cfg(not(feature = "demo"))]
use app::mail::{DEFAULT_FROM, DevMailer, InvitationSender, Mailer, Quota, ResendMailer};
use app::services::{Services, Settings};
use app::web::well_known::{AppleAppIds, AssetLinks};
use axum::Router;
use db::tokio_postgres::{self, Client, NoTls};
use tokio::sync::oneshot;
use worker::send::SendFuture;
use worker::{Env, Hyperdrive};

#[cfg(not(feature = "demo"))]
use crate::adapters::QueueProducer;
use crate::adapters::{FetchClient, R2Logos};
use crate::db_trace::{DbTrace, TracedSocket};
use crate::limits::BindingLimiter;
use crate::usage::{AnalyticsConfig, CloudflareUsage};

/// Unix milliseconds from the platform clock (`Date.now()`).
pub fn now_ms() -> u64 {
    worker::Date::now().as_millis()
}

/// The logger of this deployment (feature 032): level, environment and revision from the Worker's
/// variables, and the sink the build uses. A demo build writes through its own `DemoLog`.
#[cfg(not(feature = "demo"))]
pub fn logger(env: &Env) -> app::obs::Logger {
    let sink: Arc<dyn app::obs::LogSink> = Arc::new(crate::obs::ConsoleSink);
    logger_with(env, sink)
}

#[cfg(feature = "demo")]
pub fn logger(env: &Env) -> app::obs::Logger {
    thread_local! {
        static DEMO_LOG: OnceCell<Arc<app::demo::log::DemoLog>> = const { OnceCell::new() };
    }
    let sink = DEMO_LOG.with(|cell| {
        cell.get_or_init(|| {
            Arc::new(app::demo::log::DemoLog::new(Arc::new(
                crate::obs::ConsoleSink,
            )))
        })
        .clone()
    });
    logger_with(env, sink)
}

fn logger_with(env: &Env, sink: Arc<dyn app::obs::LogSink>) -> app::obs::Logger {
    let level = setting(env, "LOG_LEVEL")
        .map(|v| app::obs::Level::parse(&v))
        .unwrap_or(app::obs::Level::Info);
    let environment = setting(env, "ENVIRONMENT")
        .map(|v| app::obs::Environment::parse(&v))
        .unwrap_or(app::obs::Environment::Dev);
    let revision = setting(env, "GIT_REVISION").unwrap_or_default();
    app::obs::Logger::new(sink, level, environment, &revision).with_clock(now_ms)
}

/// A secret or variable by name. `.dev.vars` entries and deployed secrets are both strings on
/// `env`; a missing one is an error naming it, never its value.
pub(crate) fn setting(env: &Env, name: &str) -> worker::Result<String> {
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
    let (client, connection) = postgres_config(&hyperdrive)
        .connect_raw(socket, NoTls)
        .await?;
    worker::wasm_bindgen_futures::spawn_local(async move {
        let _ = connection.await;
    });
    Ok(client)
}

fn postgres_config(hyperdrive: &Hyperdrive) -> tokio_postgres::Config {
    let mut config = tokio_postgres::Config::new();
    config
        .host(hyperdrive.host())
        .port(hyperdrive.port())
        .user(hyperdrive.user())
        .password(hyperdrive.password())
        .dbname(hyperdrive.database());
    config
}

/// One traced socket for the HTTP invocation. Dropping its sender also drops the connection
/// future and closes the socket, including when a query or commit is still in flight.
pub fn http_db(
    env: &Env,
    context: Arc<worker::Context>,
    trace: DbTrace,
    abort: oneshot::Receiver<()>,
) -> worker::Result<Db> {
    let hyperdrive = env.hyperdrive("DB")?;
    Ok(Db::single(move || {
        Box::pin(SendFuture::new(async move {
            trace.connecting();
            let result = async {
                let socket = hyperdrive
                    .connect()
                    .map_err(|error| db::Error::Data(format!("hyperdrive socket: {error}")))?;
                let socket = TracedSocket::new(socket, context.clone(), trace.clone());
                let (client, connection) = postgres_config(&hyperdrive)
                    .connect_raw(socket, NoTls)
                    .await?;
                let connection_trace = trace.clone();
                context.wait_until(async move {
                    tokio::select! {
                        biased;
                        _ = abort => {}
                        result = connection => {
                            if result.is_err() { connection_trace.connection_failed(app::obs::Fault::ConnectionLost); }
                        }
                    }
                });
                Ok(client)
            }
            .await;
            if result.is_err() {
                trace.connection_failed(app::obs::Fault::Connect);
            }
            result
        }))
    }))
}

/// The request's database handle. The Hyperdrive connection opens when a handler first asks for
/// it, so pages that need no database cost no connection.
pub fn db(env: &Env) -> worker::Result<Db> {
    let hyperdrive = env.hyperdrive("DB")?;
    Ok(Db::single(
        move || -> BoxFuture<'static, db::Result<Client>> {
            Box::pin(SendFuture::new(connect(hyperdrive)))
        },
    ))
}

/// The producer side of `TIMETABLE_QUEUE`, which publish and the daily catch-up send through.
pub fn timetable_queue(env: &Env) -> worker::Result<TimetableQueue> {
    Ok(Arc::new(crate::queue::TimetableProducer::new(
        env.queue(crate::queue::BINDING)?,
    )))
}

/// The producer side of `EVENTS_QUEUE` (feature 004): the events of the outbox, after commit and from the sweep.
pub fn events_queue(env: &Env) -> worker::Result<EventsQueue> {
    Ok(Arc::new(crate::events::EventsProducer::new(
        env.queue(crate::events::BINDING)?,
    )))
}

/// The mailer: `EMAIL_API_KEY=dev` prints to the Worker's console, anything else is a Resend key.
/// A demo build has no mailer secret and no such function: its senders are the demo mailbox's.
#[cfg(not(feature = "demo"))]
pub fn mailer(env: &Env) -> worker::Result<Arc<dyn Mailer>> {
    app::mail::set_daily_limit(setting(env, "EMAIL_DAILY_LIMIT").ok().as_deref());
    let key = setting(env, "EMAIL_API_KEY")?;
    if key == "dev" {
        return Ok(Arc::new(DevMailer::new(|line| {
            worker::console_log!("{}", line)
        })));
    }
    Ok(Arc::new(ResendMailer::new(
        Arc::new(FetchClient),
        key,
        DEFAULT_FROM,
    )))
}

/// What the every-tick job needs to email 053's access notices.
pub fn notice_sender(env: &Env) -> worker::Result<(Arc<dyn app::mail::Mailer>, app::school_host::WebOrigin)> {
    #[cfg(feature = "demo")]
    let mailer = app::demo::mailer::outbound(db(env)?, now_ms).0;
    #[cfg(not(feature = "demo"))]
    let mailer = mailer(env)?;
    Ok((logged_mailer(mailer, &logger(env)), settings(env)?.app_origin))
}

/// The demo's limits from the Worker's variables (`DEMO_MAX_COPIES`, `DEMO_COPIES_PER_HOUR`).
#[cfg(feature = "demo")]
pub fn demo_settings(env: &Env) -> app::demo::Settings {
    let defaults = app::demo::Settings::default();
    let number = |name: &str, default: i32| {
        setting(env, name)
            .ok()
            .and_then(|v| v.trim().parse::<i32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(default)
    };
    app::demo::Settings {
        max_copies: number("DEMO_MAX_COPIES", defaults.max_copies),
        copies_per_hour: number("DEMO_COPIES_PER_HOUR", defaults.copies_per_hour),
    }
}

/// Everything handlers need besides the database. A demo build has no email queue and no provider
/// secret (feature 010 FR-012, research R6): what it would send is stored in the copy's demo mailbox
/// through a connection of its own, because a request holds its own while it queues an invitation.
fn profile_photos(env: &Env) -> Option<Arc<dyn app::services::LogoStore>> {
    // Code deployments can precede the infrastructure apply in an existing environment.
    env.bucket("PROFILE_PHOTOS")
        .ok()
        .map(|bucket| Arc::new(R2Logos::new(bucket)) as Arc<dyn app::services::LogoStore>)
}

#[cfg(feature = "demo")]
pub fn services(env: &Env, ctx: Arc<worker::Context>) -> worker::Result<Services> {
    let (mailer, invitations, inbox) = app::demo::mailer::outbound(db(env)?, now_ms);
    let log = logger(env);
    Ok(Services {
        settings: settings(env)?,
        mailer: logged_mailer(mailer, &log),
        inbox: Some(logged_outbound(inbox, &log)),
        invitations,
        logos: Arc::new(R2Logos::new(env.bucket("LOGOS")?)),
        profile_photos: profile_photos(env),
        code_limiter: Arc::new(BindingLimiter::new(env.rate_limiter("CODE_LIMITER")?)),
        background: Arc::new(crate::adapters::WaitUntil::new(ctx)),
        pdf: Arc::new(crate::pdf::BrowserRun::new(env.clone())),
    })
}

/// Everything handlers need besides the database.
#[cfg(not(feature = "demo"))]
pub fn services(env: &Env, ctx: Arc<worker::Context>) -> worker::Result<Services> {
    Ok(Services {
        settings: settings(env)?,
        mailer: logged_mailer(mailer(env)?, &logger(env)),
        inbox: None,
        invitations: InvitationSender::new(
            Arc::new(QueueProducer::new(env.queue("EMAIL_QUEUE")?)),
            Quota::default(),
        ),
        logos: Arc::new(R2Logos::new(env.bucket("LOGOS")?)),
        profile_photos: profile_photos(env),
        code_limiter: Arc::new(BindingLimiter::new(env.rate_limiter("CODE_LIMITER")?)),
        background: Arc::new(crate::adapters::WaitUntil::new(ctx)),
        pdf: Arc::new(crate::pdf::BrowserRun::new(env.clone())),
    })
}

/// Android App Links fingerprints (`ANDROID_APP_CERT_SHA256`, comma-separated). Empty when unset.
pub fn asset_links(env: &Env) -> AssetLinks {
    setting(env, "ANDROID_APP_CERT_SHA256")
        .map(|raw| AssetLinks::from_csv(&raw))
        .unwrap_or_default()
}

/// iOS universal-link app IDs (`IOS_APP_IDS`, comma-separated). Empty when unset.
pub fn apple_app_ids(env: &Env) -> AppleAppIds {
    setting(env, "IOS_APP_IDS")
        .map(|raw| AppleAppIds::from_csv(&raw))
        .unwrap_or_default()
}

/// The store reviewer's sign-in (`REVIEW_SIGN_IN`, `email:code`; feature 036). `None`, and so off,
/// when unset, empty or malformed. Never in the demo build.
#[cfg(not(feature = "demo"))]
pub fn review_sign_in(env: &Env) -> Option<app::code::ReviewSignIn> {
    setting(env, "REVIEW_SIGN_IN").ok().and_then(|raw| app::code::ReviewSignIn::parse(&raw))
}

/// Feature 062: demo builds never export metrics to any external service.
#[cfg(feature = "demo")]
pub fn metrics_exporter(_env: &Env) -> Arc<dyn app::business_metrics::MetricsExporter> {
    Arc::new(app::business_metrics::NoopMetricsExporter)
}

/// Feature 062: only production with configured credentials exports OTLP metrics.
#[cfg(not(feature = "demo"))]
pub fn metrics_exporter(env: &Env) -> Arc<dyn app::business_metrics::MetricsExporter> {
    let is_prod = setting(env, "ENVIRONMENT").is_ok_and(|v| v.trim().eq_ignore_ascii_case("production"));
    if !is_prod {
        return Arc::new(app::business_metrics::NoopMetricsExporter);
    }
    match (
        setting(env, "GRAFANA_OTLP_ENDPOINT"),
        setting(env, "GRAFANA_OTLP_AUTHORIZATION"),
    ) {
        (Ok(endpoint), Ok(authorization))
            if !endpoint.trim().is_empty() && !authorization.trim().is_empty() =>
        {
            Arc::new(app::business_metrics::OtlpHttpMetricsExporter::new(
                Arc::new(FetchClient),
                endpoint,
                authorization,
            ))
        }
        _ => Arc::new(app::business_metrics::NoopMetricsExporter),
    }
}

/// Daily usage source (`CLOUDFLARE_ANALYTICS_TOKEN` + `CLOUDFLARE_ACCOUNT_ID`). Returns a no-op
/// source when those credentials are not provisioned yet (feature 001 T084).
pub fn usage_source(env: &Env) -> Arc<dyn UsageSource> {
    let config = match (
        setting(env, "CLOUDFLARE_ANALYTICS_TOKEN"),
        setting(env, "CLOUDFLARE_ACCOUNT_ID"),
    ) {
        (Ok(api_token), Ok(account_id))
            if !api_token.trim().is_empty() && !account_id.trim().is_empty() =>
        {
            Some(AnalyticsConfig {
                api_token,
                account_id,
                worker_name: setting(env, "WORKER_NAME")
                    .ok()
                    .filter(|v| !v.trim().is_empty()),
            })
        }
        _ => None,
    };
    Arc::new(CloudflareUsage::new(Arc::new(FetchClient), config))
}

/// The provider remains available for ending rooms after new admissions are disabled.
pub(crate) fn realtimekit(env: &Env) -> Option<app::realtimekit::RealtimeKit> {
    #[cfg(feature = "demo")]
    {
        let _ = env;
        None
    }
    #[cfg(not(feature = "demo"))]
    {
        let uuid = |name| setting(env, name).ok()?.parse().ok();
        app::realtimekit::RealtimeKit::new(
            Arc::new(FetchClient),
            &setting(env, "CLOUDFLARE_ACCOUNT_ID").ok()?,
            uuid("REALTIMEKIT_APP_ID")?,
            &env.secret("REALTIMEKIT_API_TOKEN").ok()?.to_string(),
            app::realtimekit::Presets {
                host: uuid("REALTIMEKIT_HOST_PRESET_ID")?,
                listener: uuid("REALTIMEKIT_LISTENER_PRESET_ID")?,
                speaker: uuid("REALTIMEKIT_SPEAKER_PRESET_ID")?,
            },
        )
    }
}

/// Which features are released (055). A demo build answers on without a provider (FR-012).
#[cfg(feature = "demo")]
pub fn releases(_env: &Env) -> &'static app::release::Releases {
    &app::release::NONE
}

/// Which features are released (055), one per isolate. Local development may set them with
/// `RELEASE_OVERRIDES`.
#[cfg(not(feature = "demo"))]
pub fn releases(env: &Env) -> &'static app::release::Releases {
    thread_local! {
        static RELEASES: OnceCell<&'static app::release::Releases> = const { OnceCell::new() };
    }
    RELEASES.with(|cell| {
        *cell.get_or_init(|| {
            let dev = setting(env, "ENVIRONMENT").is_ok_and(|value| value == "dev");
            match setting(env, "RELEASE_OVERRIDES") {
                Ok(overrides) if dev => app::release::Releases::overrides(&overrides),
                _ => app::release::Releases::new(crate::flagship::FlagshipProvider::new(env)),
            }
        })
    })
}

/// The router configuration. `/design` is served outside production: `ENVIRONMENT` is `staging`
/// (or `dev`); it stays off when the variable is absent (render-wrangler.sh sets it on deploy).
pub fn config(env: &Env) -> Config {
    let environment = setting(env, "ENVIRONMENT").unwrap_or_default();
    Config {
        design_reference: matches!(environment.as_str(), "staging" | "dev"),
        voice_live: realtimekit(env).is_some(),
        releases: releases(env),
        now_ms,
        ..Config::default()
    }
}

thread_local! {
    static ROUTER: OnceCell<Router> = const { OnceCell::new() };
    #[cfg(not(feature = "demo"))]
    static BROWSER_TELEMETRY: OnceCell<Option<Arc<app::browser_telemetry::BrowserTelemetry>>> = const { OnceCell::new() };
    /// Whether the demo database has passed the startup guard in this isolate.
    #[cfg(feature = "demo")]
    static DEMO_CHECKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn browser_telemetry(env: &Env) -> Option<Arc<app::browser_telemetry::BrowserTelemetry>> {
    #[cfg(feature = "demo")]
    {
        let _ = env;
        None
    }
    #[cfg(not(feature = "demo"))]
    BROWSER_TELEMETRY.with(|cell| {
        cell.get_or_init(|| {
            app::browser_telemetry::BrowserTelemetry::production(
                &setting(env, "ENVIRONMENT").ok()?,
                &setting(env, "SENTRY_DSN_WEB").ok()?,
                &setting(env, "GIT_REVISION").unwrap_or_default(),
            )
        }).clone()
    })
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
pub fn router(env: &Env) -> worker::Result<Router> {
    ROUTER.with(|cell| {
        if let Some(router) = cell.get() {
            return Ok(router.clone());
        }
        let origin = web_origin(env)?;
        Ok(cell
            .get_or_init(|| {
                let router = app::router_for_origin(config(env), &origin);
                if let Some(media) = realtimekit(env) {
                    router.layer(axum::Extension(media))
                } else {
                    router
                }
            })
            .clone())
    })
}

fn web_origin(env: &Env) -> worker::Result<app::school_host::WebOrigin> {
    let origin = setting(env, "APP_ORIGIN")?;
    if setting(env, "ENVIRONMENT")? == "production" {
        // Older deploy outputs have no wildcard. Do not send links to an uninstalled route.
        let enabled = match env
            .var("SCHOOL_HOSTS_ENABLED")
            .ok()
            .map(|v| v.to_string())
            .as_deref()
        {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => {
                return Err(worker::Error::RustError(
                    "invalid SCHOOL_HOSTS_ENABLED".into(),
                ));
            }
        };
        app::school_host::WebOrigin::production(&origin, enabled)
            .map_err(|e| worker::Error::RustError(e.into()))
    } else {
        Ok(origin.into())
    }
}

/// Every outbound send leaves one `ev=send` line (feature 032 FR-005): channel, school, outcome and class.
fn logged_mailer(
    inner: Arc<dyn app::mail::Mailer>,
    log: &app::obs::Logger,
) -> Arc<dyn app::mail::Mailer> {
    Arc::new(app::obs::decorators::LoggedMailer::new(inner, log.clone()))
}

fn logged_outbound(
    inner: app::inbox::delivery::Outbound,
    log: &app::obs::Logger,
) -> app::inbox::delivery::Outbound {
    app::inbox::delivery::Outbound {
        push: Arc::new(app::obs::decorators::LoggedPush::new(
            inner.push,
            log.clone(),
        )),
        email: inner.email,
        releases: inner.releases,
        log: Some(log.clone()),
    }
}

pub fn settings(env: &Env) -> worker::Result<Settings> {
    Ok(Settings {
        app_origin: web_origin(env)?,
        otp_pepper: setting(env, "OTP_PEPPER")?,
        // Optional: the secret is pushed after the code on a deploy (feature 020).
        check_in_secret: setting(env, "CHECK_IN_SECRET").unwrap_or_default(),
    })
}

#[cfg(feature = "demo")]
pub fn inbox_outbound(env: &Env) -> worker::Result<app::inbox::delivery::Outbound> {
    let (_, _, inbox) = app::demo::mailer::outbound(db(env)?, now_ms);
    Ok(logged_outbound(inbox, &logger(env)))
}

#[cfg(not(feature = "demo"))]
pub fn inbox_outbound(env: &Env) -> worker::Result<app::inbox::delivery::Outbound> {
    let log = logger(env);
    Ok(logged_outbound(
        app::inbox::delivery::Outbound {
            releases: releases(env),
            push: Arc::new(crate::push::Providers::from_env(env)),
            email: Arc::new(app::inbox::delivery::MailTransport(mailer(env)?)),
            log: Some(log.clone()),
        },
        &log,
    ))
}
