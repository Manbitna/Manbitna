//! Feature 053 FR-003: emails the notices an access wrote for the school's managers. In the product
//! they are already there (the database writes them with the access); the email is sent at once after
//! an open or an end, and the every-tick sweep retries what failed.

use db::context::begin_job;
use db::operator_access::{self, Notice};
use i18n::{Args, Lang, Translator};
use uuid::Uuid;

use crate::http::Db;
use crate::jobs::{JobError, job_id};
use crate::mail::{Email, Mailer, render_operator_access};
use crate::school_host::WebOrigin;
use crate::services::Services;
use crate::render::SchoolFormat;

fn email(n: &Notice, to: &str, origin: &WebOrigin) -> askama::Result<Email> {
    let tr = Translator::new(Lang::parse(&n.language).unwrap_or(Lang::DEFAULT), arabic::DigitSystem::Latn);
    let subject = match n.kind.as_str() {
        "opened" => "email-operator-opened",
        "ended" => "email-operator-ended",
        "address_changed" => "email-operator-address",
        _ => "email-operator-permissions",
    };
    let line = tr.t_args(subject, &Args::new().str("school", n.school_name_ar.clone()));
    let level = tr.t(match n.level {
        operator_access::Level::Read => "support-level-read",
        operator_access::Level::Act => "support-level-act",
    });
    let mut details = vec![
        (tr.t("email-operator-who"), n.operator_email.clone()),
        (tr.t("email-operator-level"), level),
        (tr.t("email-operator-reason"), n.reason.clone()),
        (tr.t("email-operator-when"), SchoolFormat::of(tr, &n.month_names, &n.calendar_display, "").moment(n.happened_at)),
    ];
    if let Some(name) = &n.subject_name {
        details.insert(0, (tr.t("email-operator-person"), name.clone()));
    }
    let base = origin.for_school(&n.school_slug);
    // The old address may belong to nobody with a role here any more: it gets the school's door.
    let page = if n.to_old { String::new() } else { format!("{}/admin/support", n.role) };
    let url = format!("{}/s/{}/{page}", base.trim_end_matches('/'), n.school_slug);
    render_operator_access(to, &line, &details, &url, tr, format!("operator-notice-{}", n.id))
}

/// Sends the unsent notices of one school.
pub async fn deliver(db: &Db, mailer: &dyn Mailer, origin: &WebOrigin, school_id: Uuid, now_ms: u64) -> Result<usize, JobError> {
    let mut conn = db.lease().await.map_err(|_| JobError("notice database unavailable".into()))?;
    let job = begin_job(&mut conn, school_id, job_id(now_ms)).await?;
    let mut sent = 0;
    for notice in operator_access::pending_notices(&job).await? {
        // A manager with no address still has the notice in the product.
        let done = match &notice.email {
            None => true,
            Some(to) => {
                let message = email(&notice, to, origin).map_err(|e| JobError(e.to_string()))?;
                let ok = mailer.send_for_school(school_id, &message).await.is_ok();
                sent += usize::from(ok);
                ok
            }
        };
        operator_access::notice_attempted(&job, notice.id, done).await?;
    }
    job.commit().await?;
    Ok(sent)
}

/// The every-tick retry.
pub async fn sweep(db: &Db, mailer: &dyn Mailer, origin: &WebOrigin, now_ms: u64) -> Result<usize, JobError> {
    let schools = {
        let conn = db.lease().await.map_err(|_| JobError("notice database unavailable".into()))?;
        operator_access::schools_with_notices(&*conn).await?
    };
    let mut sent = 0;
    for school in schools {
        sent += deliver(db, mailer, origin, school, now_ms).await?;
    }
    Ok(sent)
}

/// The request that opened or ended an access does not wait for the email where the platform can
/// finish it after the response.
pub async fn send_soon(db: Db, services: &Services, school_id: Uuid, now_ms: u64) {
    let (mailer, origin) = (services.mailer.clone(), services.settings.app_origin.clone());
    services
        .background
        .defer(Box::pin(async move {
            // What fails stays in the outbox for the sweep.
            let _ = deliver(&db, &*mailer, &origin, school_id, now_ms).await;
        }))
        .await;
}
