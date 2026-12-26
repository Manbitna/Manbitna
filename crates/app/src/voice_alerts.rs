//! Simulated lesson-start alerts (052 FR-006 to FR-008, FR-018).

use std::collections::HashMap;

use db::context::{Job, begin_job};
use db::tokio_postgres::types::Type;
use domain::notifications::Category;
use i18n::{Args, Lang, Translator};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::http::{Db, uuid_v7};

const PUSH: &str = "inbox_push";
const EMAIL: &str = "inbox_email";

/// The mailbox already deduplicates dispatches by key inside the demo copy.
fn dispatch_key(lesson: Uuid, membership: Uuid, pupil: Uuid, channel: &str) -> Uuid {
    let mut sha = Sha256::new();
    sha.update(b"manbitna.demo.voice-started");
    sha.update(lesson.as_bytes());
    sha.update(membership.as_bytes());
    sha.update(pupil.as_bytes());
    sha.update(channel.as_bytes());
    let mut key = [0; 16];
    key.copy_from_slice(&sha.finalize()[..16]);
    Uuid::from_bytes(key)
}

struct Route {
    email: String,
    label: String,
    slug: String,
    school: String,
    translator: Translator,
    push: bool,
    mail: bool,
}

async fn routes(job: &Job<'_>, members: &[Uuid]) -> db::Result<HashMap<Uuid, Route>> {
    let rows = job
        .tx
        .query_typed(
            "SELECT m.id, a.email, coalesce(p.name_ar, p.name_latin, a.email), s.slug,
                    s.name_ar, s.name_latin,
                    CASE WHEN a.language = ANY(s.enabled_languages) THEN a.language
                         ELSE s.default_language END,
                    s.digit_system::text,
                    coalesce(pref.enabled, true) AND EXISTS (
                        SELECT FROM inbox_devices d
                        WHERE d.school_id = s.id AND d.membership_id = m.id AND d.kind = 'demo'
                          AND d.revoked_at IS NULL AND d.expires_at > now()
                          AND app.inbox_delivery_session(m.id, d.session_id, true)
                    ),
                    coalesce(mail.enabled, false)
             FROM schools s
             JOIN memberships m ON m.school_id = s.id AND m.id = ANY ($1)
             JOIN persons p ON p.school_id = s.id AND p.id = m.person_id AND p.archived_at IS NULL
             CROSS JOIN LATERAL app.inbox_delivery_account(m.id) a
             LEFT JOIN notification_preferences pref ON pref.school_id = s.id
                    AND pref.membership_id = m.id AND pref.category = $2
             LEFT JOIN notification_email_preferences mail ON mail.school_id = s.id
                    AND mail.membership_id = m.id AND mail.category = $2
             WHERE s.id = app.current_school_id()",
            &[
                (&members, Type::UUID_ARRAY),
                (&Category::VoiceLessons.code(), Type::TEXT),
            ],
        )
        .await?;
    rows.into_iter()
        .map(|r| {
            let language: &str = r.try_get(6)?;
            let lang = Lang::parse(language).unwrap_or(Lang::DEFAULT);
            let name_ar: String = r.try_get(4)?;
            let name_latin: Option<String> = r.try_get(5)?;
            let school = if lang == Lang::Ar {
                name_ar
            } else {
                name_latin.unwrap_or(name_ar)
            };
            let digits: &str = r.try_get(7)?;
            Ok((
                r.try_get(0)?,
                Route {
                    email: r.try_get(1)?,
                    label: r.try_get(2)?,
                    slug: r.try_get(3)?,
                    school,
                    translator: Translator::new(
                        lang,
                        arabic::DigitSystem::from_code(digits).unwrap_or(arabic::DigitSystem::Latn),
                    ),
                    push: r.try_get(8)?,
                    mail: r.try_get(9)?,
                },
            ))
        })
        .collect()
}

#[derive(serde::Serialize)]
struct Message<'a> {
    key: Uuid,
    kind: &'static str,
    recipient: &'a str,
    subject: &'a str,
    body: String,
}

pub(crate) async fn deliver(db: &Db, school: Uuid, lesson: Uuid, now_ms: u64) -> db::Result<()> {
    let mut conn = db.lease().await?;
    let job = begin_job(&mut conn, school, uuid_v7(now_ms)).await?;
    let recipients = db::voice_lessons::delivery_recipients(&job, lesson)
        .await
        .map_err(|_| db::Error::Data("voice alert recipients unavailable".into()))?;
    if recipients.is_empty() {
        return job.commit().await;
    }
    let members: Vec<_> = recipients.iter().map(|r| r.membership_id).collect();
    let routes = routes(&job, &members).await?;
    let mut messages = Vec::new();
    for recipient in &recipients {
        let Some(route) = routes.get(&recipient.membership_id) else {
            continue;
        };
        if !route.push && !route.mail {
            continue;
        }
        let line = route.translator.t_args(
            "voice-alert-started",
            &Args::new()
                .str("child", recipient.pupil.name.clone())
                .str("group", recipient.group.clone())
                .str("teacher", recipient.teacher.clone()),
        );
        let href = format!(
            "/s/{}/{}/voice-lessons/{}?child={}",
            route.slug,
            recipient.role.as_str(),
            lesson,
            recipient.pupil.id
        );
        if route.push {
            messages.push(Message {
                key: dispatch_key(lesson, recipient.membership_id, recipient.pupil.id, PUSH),
                kind: PUSH,
                recipient: &route.label,
                subject: &route.school,
                body: format!("{line}\n{href}"),
            });
        }
        if route.mail {
            messages.push(Message {
                key: dispatch_key(lesson, recipient.membership_id, recipient.pupil.id, EMAIL),
                kind: EMAIL,
                recipient: &route.email,
                subject: &route.school,
                body: format!("{line}\n{}\n{href}", route.translator.t("voice-alert-open")),
            });
        }
    }
    if !messages.is_empty() {
        let payload = serde_json::to_value(messages)
            .map_err(|_| db::Error::Data("voice alerts could not be rendered".into()))?;
        job.tx
            .query_typed(
                "SELECT app.demo_store_inbox_message(m.key, m.kind, m.recipient, m.subject, m.body)
                 FROM jsonb_to_recordset($1) AS m(
                     key uuid, kind text, recipient text, subject text, body text
                 )",
                &[(&payload, Type::JSONB)],
            )
            .await?;
    }
    job.commit().await
}
