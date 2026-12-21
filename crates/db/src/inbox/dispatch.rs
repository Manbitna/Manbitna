//! Notification consent and recoverable dispatches. Credential values stay inside the adapter.

use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::{Job, Request};
use crate::inbox::{Refusal, commands::reserve};

const SCOPE: &str = include_str!("dispatch_scope.sql");
const FEATURE_SCOPE: &str = include_str!("feature_scope.sql");

fn feature_scope(intent: &str, member_filter: &str, dispatch: bool) -> String {
    use crate::conversations::access::LIVE_ELIGIBLE_RELATIONSHIPS;
    use super::threads::{THREAD_SCOPE, OFFICE_DUTIES, HANDOVER_SCOPE};
    FEATURE_SCOPE
        .replace("FEATURE_INTENT_ID", intent)
        .replace("FEATURE_MEMBER_FILTER", member_filter)
        .replace("FEATURE_DISPATCH", if dispatch { "true" } else { "false" })
        .replace("CONVERSATION_SCOPE", LIVE_ELIGIBLE_RELATIONSHIPS)
        .replace("THREAD_SCOPE", &format!("{THREAD_SCOPE}{OFFICE_DUTIES}{HANDOVER_SCOPE}"))
}

fn scope(intent: &str, member_filter: &str) -> String {
    let feature = feature_scope(intent, member_filter, true);
    format!("{SCOPE}{feature},
        eligible AS (
            SELECT n.*, NULL::uuid AS feature_membership_id, NULL::uuid AS feature_pupil_id
            FROM notice_eligible n WHERE n.intent_id = {intent}
            UNION ALL
            SELECT i.id, i.school_id, i.feature_kind, i.deadline, coalesce(a.pupil_id, m.id), m.id,
                   CASE WHEN route.language = ANY (i.enabled_languages) THEN route.language ELSE i.default_language END,
                   i.digit_system, i.name_ar, i.name_latin, route.email,
                   coalesce(person.name_ar, person.name_latin), false, m.push_enabled,
                   i.category, NULL::text, m.id, a.pupil_id
            FROM feature_intent i JOIN feature_members m ON m.school_id = i.school_id
            JOIN (SELECT DISTINCT membership_id, pupil_id FROM feature_audience) a ON a.membership_id = m.id
            JOIN persons person ON person.school_id = m.school_id AND person.id = m.person_id
            CROSS JOIN LATERAL app.inbox_delivery_account(m.id) AS route
        )")
}

const PAGE: i64 = 25;

pub enum Device<'a> {
    Fcm(&'a str),
    Apns(&'a str),
    WebPush {
        endpoint: &'a str,
        p256dh: &'a str,
        auth: &'a str,
    },
    Demo,
}

impl Device<'_> {
    fn fields(&self) -> (&str, &str, Option<&str>, Option<&str>) {
        match self {
            Self::Fcm(token) => ("fcm", token, None, None),
            Self::Apns(token) => ("apns", token, None, None),
            Self::WebPush {
                endpoint,
                p256dh,
                auth,
            } => ("web_push", endpoint, Some(p256dh), Some(auth)),
            Self::Demo => ("demo", "", None, None),
        }
    }
}

pub struct Preferences {
    pub email_enabled: bool,
    pub registrations: Vec<Uuid>,
}

pub async fn preferences(req: &Request<'_>) -> Result<Preferences> {
    let membership = req.actor.membership_id;
    let session = req.actor.session_id;
    let rows = req.tx.query_typed("SELECT EXISTS (SELECT FROM inbox_email_preferences
                WHERE school_id = app.current_school_id() AND membership_id = $1 AND enabled_at IS NOT NULL),
            ARRAY(SELECT id FROM inbox_devices WHERE school_id = app.current_school_id()
                AND membership_id = $1 AND (kind = 'demo' OR session_id = $2) AND revoked_at IS NULL AND expires_at > now() ORDER BY id)",
        &[(&membership, Type::UUID), (&session, Type::UUID)]).await?;
    let r = &rows[0];
    Ok(Preferences {
        email_enabled: r.get(0),
        registrations: r.get(1),
    })
}

pub async fn web_registrations(req: &Request<'_>) -> Result<Vec<Uuid>> {
    let rows = req.tx.query_typed(
        "SELECT id FROM inbox_devices WHERE school_id = app.current_school_id()
           AND membership_id = app.current_membership_id() AND revoked_at IS NULL AND expires_at > now()
           AND ((kind = 'web_push' AND session_id = $1) OR ($2 AND kind = 'demo')) ORDER BY id",
        &[(&req.actor.session_id, Type::UUID), (&cfg!(feature = "demo"), Type::BOOL)],
    ).await?;
    Ok(rows.iter().map(|row| row.get(0)).collect())
}

/// Browser permission or subscription was lost in this session. Keep other devices and roles.
pub async fn revoke_current_web_registrations(req: &Request<'_>) -> Result<()> {
    req.tx.execute_typed(
        "UPDATE inbox_devices SET revoked_at = now()
          WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()
            AND session_id = $1 AND kind = 'web_push' AND revoked_at IS NULL",
        &[(&req.actor.session_id, Type::UUID)],
    ).await?;
    Ok(())
}

pub async fn set_email(
    req: &Request<'_>,
    enabled: bool,
    key: Uuid,
) -> std::result::Result<(), Refusal> {
    let receipt = reserve(
        req,
        "inbox.email_consent",
        key,
        &json!(enabled),
        Some(req.actor.membership_id),
        1,
    )
    .await?;
    if !receipt.replay {
        req.tx.execute_typed("INSERT INTO inbox_email_preferences (id, school_id, membership_id, enabled_at)
                VALUES (app.uuid_v7(), app.current_school_id(), app.current_membership_id(), CASE WHEN $1 THEN now() END)
                ON CONFLICT (school_id, membership_id) DO UPDATE SET enabled_at = excluded.enabled_at",
            &[(&enabled, Type::BOOL)]).await?;
    }
    Ok(())
}

pub async fn register(
    req: &Request<'_>,
    device: Device<'_>,
    key: Uuid,
) -> std::result::Result<Uuid, Refusal> {
    let (kind, destination, p256dh, auth) = device.fields();
    let session = req.actor.session_id;
    let account = req.actor.account_id;
    let identity = if kind == "demo" {
        req.actor.membership_id.to_string()
    } else {
        destination.to_string()
    };
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended(app.current_school_id()::text, 6181))",
            &[],
        )
        .await?;
    let existing = req.tx.query_typed(
        "SELECT id FROM inbox_devices WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()
           AND kind = $1 AND destination_key = sha256(convert_to($2, 'UTF8')) AND revoked_at IS NULL",
        &[(&kind, Type::TEXT), (&identity, Type::TEXT)]
    ).await?.first().map(|row| row.get::<_, Uuid>(0));
    let payload = json!([session, kind, destination, p256dh, auth]);
    let command = reserve(req, "inbox.register_device", key, &payload, existing, 1).await?;
    if command.replay {
        return preferences(req)
            .await?
            .registrations
            .contains(&command.id)
            .then_some(command.id)
            .ok_or(Refusal::Missing);
    }
    req.tx.execute_typed(
        "UPDATE inbox_devices d SET revoked_at = now() FROM memberships m
         WHERE d.school_id = app.current_school_id() AND m.school_id = d.school_id AND m.id = d.membership_id
           AND d.kind = $1 AND d.revoked_at IS NULL AND d.id <> $3
           AND ((d.destination_key = sha256(convert_to($2, 'UTF8')) AND m.account_id IS DISTINCT FROM $4)
                OR (d.session_id = $5 AND d.membership_id = app.current_membership_id()))",
        &[
            (&kind, Type::TEXT),
            (&identity, Type::TEXT),
            (&command.id, Type::UUID),
            (&account, Type::UUID),
            (&session, Type::UUID),
        ]
    ).await?;
    req.tx.execute_typed(
        "INSERT INTO inbox_devices (id, school_id, membership_id, session_id, kind, destination_key, destination, p256dh, auth_key, expires_at)
         VALUES ($1, app.current_school_id(), app.current_membership_id(), $2, $3, sha256(convert_to($4, 'UTF8')),
             $5, $6, $7, now() + interval '30 days')
         ON CONFLICT (id) DO UPDATE SET session_id = excluded.session_id, expires_at = excluded.expires_at,
             p256dh = excluded.p256dh, auth_key = excluded.auth_key",
        &[
            (&command.id, Type::UUID),
            (&session, Type::UUID),
            (&kind, Type::TEXT),
            (&identity, Type::TEXT),
            (&destination, Type::TEXT),
            (&p256dh, Type::TEXT),
            (&auth, Type::TEXT),
        ]
    ).await?;
    Ok(command.id)
}

pub async fn revoke(req: &Request<'_>, id: Uuid, key: Uuid) -> std::result::Result<(), Refusal> {
    let command = reserve(
        req,
        "inbox.revoke_device",
        key,
        &json!([id, req.actor.session_id]),
        Some(id),
        1,
    )
    .await?;
    let rows = req
        .tx
        .query_typed(
            "UPDATE inbox_devices SET revoked_at = coalesce(revoked_at, now())
         WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()
           AND id = $1 AND (kind = 'demo' OR session_id = $2) RETURNING id",
            &[(&command.id, Type::UUID), (&req.actor.session_id, Type::UUID)],
        )
        .await?;
    rows.first().map(|_| ()).ok_or(Refusal::Missing)
}

pub async fn intent_for_revision(
    req: &Request<'_>,
    notice: Uuid,
    revision: i32,
) -> Result<Option<Uuid>> {
    Ok(req
        .tx
        .query_typed(
            "SELECT id FROM inbox_alert_intents WHERE school_id = app.current_school_id()
        AND notice_id = $1 AND revision = $2 AND reminder_id IS NULL AND NOT complete",
            &[(&notice, Type::UUID), (&revision, Type::INT4)],
        )
        .await?
        .first()
        .map(|row| row.get(0)))
}

/// The pending publication alerts of one send: the notice's own, and for a child-specific item every
/// other pupil's copy of the same send (FR-031), so a sender can announce them all at once.
pub async fn publication_intents(req: &Request<'_>, notice: Uuid) -> Result<Vec<Uuid>> {
    Ok(req
        .tx
        .query_typed(
            "SELECT i.id FROM inbox_alert_intents i
             WHERE i.school_id = app.current_school_id() AND i.revision = 1 AND i.kind = 'publication'
               AND NOT i.complete AND (i.notice_id = $1 OR i.notice_id IN (
                   SELECT other.notice_id FROM inbox_child_items item
                   JOIN inbox_child_items other ON other.school_id = item.school_id AND other.draft_id = item.draft_id
                   WHERE item.school_id = app.current_school_id() AND item.notice_id = $1))
             ORDER BY i.id",
            &[(&notice, Type::UUID)],
        )
        .await?
        .iter()
        .map(|row| row.get(0))
        .collect())
}

pub struct Fanout {
    pub dispatches: Vec<Uuid>,
    pub more: bool,
}

pub async fn expand(job: &Job<'_>, intent: Uuid) -> Result<Fanout> {
    let targets = job
        .tx
        .query_typed(
            "SELECT cursor_recipient_id, cursor_registration_id, feature_kind FROM inbox_alert_intents
         WHERE school_id = app.current_school_id() AND id = $1 AND NOT complete AND (feature_ready_at IS NULL OR feature_ready_at <= now()) FOR UPDATE",
            &[(&intent, Type::UUID)],
        )
        .await?;
    let Some(target) = targets.first() else {
        return Ok(Fanout {
            dispatches: Vec::new(),
            more: false,
        });
    };
    let feature: Option<String> = target.get(2);
    if let Some(kind @ ("suggestion_submission" | "progress")) = feature.as_deref() {
        job.tx.query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended(app.current_school_id()::text || $1, 37084))",
            &[(&kind, Type::TEXT)],
        ).await?;
    }
    let recipient: Option<Uuid> = target.get(0);
    let registration: Option<Uuid> = target.get(1);
    let scope = scope("$1", "true");
    let sql = format!("{scope},
        next_rows AS MATERIALIZED (
            SELECT e.recipient_id, e.feature_membership_id, e.feature_pupil_id, d.id AS registration_id,
                   coalesce(d.id, '00000000-0000-0000-0000-000000000000') AS target_cursor
            FROM eligible e LEFT JOIN live_devices d ON d.school_id = e.school_id AND d.membership_id = e.membership_id
            WHERE e.intent_id = $1 AND (d.id IS NOT NULL OR e.email_enabled)
              AND (e.feature_membership_id IS NULL OR e.push_enabled)
              AND ($2::uuid IS NULL OR (e.recipient_id, coalesce(d.id, '00000000-0000-0000-0000-000000000000'))
                   > ($2, coalesce($3::uuid, '00000000-0000-0000-0000-000000000000')))
            ORDER BY e.recipient_id, target_cursor LIMIT ($4 + 1)
        ), page AS MATERIALIZED (
            SELECT * FROM next_rows ORDER BY recipient_id, target_cursor LIMIT $4
        ), inserted AS (
            INSERT INTO inbox_dispatches (id, school_id, intent_id, recipient_id, channel, target_id, registration_id, feature_membership_id, feature_pupil_id)
            SELECT app.uuid_v7(), app.current_school_id(), $1, CASE WHEN feature_membership_id IS NULL THEN recipient_id END,
                   CASE WHEN registration_id IS NULL THEN 'email' ELSE 'push' END, registration_id, registration_id, feature_membership_id, feature_pupil_id FROM page
            ON CONFLICT DO NOTHING RETURNING id
        )
        SELECT (SELECT count(*) > $4 FROM next_rows), ARRAY(SELECT id FROM inserted),
               (SELECT recipient_id FROM page ORDER BY recipient_id DESC, target_cursor DESC LIMIT 1),
               (SELECT registration_id FROM page ORDER BY recipient_id DESC, target_cursor DESC LIMIT 1)");
    let rows = job
        .tx
        .query_typed(
            &sql,
            &[
                (&intent, Type::UUID),
                (&recipient, Type::UUID),
                (&registration, Type::UUID),
                (&PAGE, Type::INT8),
            ],
        )
        .await?;
    let row = &rows[0];
    let more: bool = row.get(0);
    let recipient: Option<Uuid> = row.get(2);
    let registration: Option<Uuid> = row.get(3);
    job.tx.execute_typed("UPDATE inbox_alert_intents SET cursor_recipient_id = $2, cursor_registration_id = $3, complete = NOT $4
        WHERE school_id = app.current_school_id() AND id = $1",
        &[(&intent, Type::UUID), (&recipient, Type::UUID), (&registration, Type::UUID), (&more, Type::BOOL)]).await?;
    Ok(Fanout {
        dispatches: row.get(1),
        more,
    })
}

pub struct Target {
    pub dispatch_id: Uuid,
    pub lease_id: Uuid,
    pub registration_id: Option<Uuid>,
    pub membership_id: Uuid,
    pub recipient_id: Uuid,
    pub feature: bool,
    pub attempts: i32,
    pub ttl_seconds: u32,
    pub language: String,
    pub digit_system: String,
    pub school: String,
    pub school_slug: String,
    pub school_name_ar: String,
    pub school_name_latin: Option<String>,
    pub palette_id: String,
    pub logo_object_key: Option<String>,
    pub email: String,
    pub demo_label: String,
    pub kind: Option<String>,
    pub destination: Option<String>,
    pub p256dh: Option<String>,
    pub auth: Option<String>,
    /// 037 category code sent with the push (contract D).
    pub category: String,
    /// The inventory row (`domain::notifications::Event`) that picks the wording, if any.
    pub event: Option<String>,
}

pub struct Claim {
    pub target: Option<Target>,
    pub fallback: Option<Uuid>,
}

pub async fn claim(job: &Job<'_>, dispatch: Uuid, lease: Uuid) -> Result<Claim> {
    let intent = "(SELECT intent_id FROM inbox_dispatches WHERE school_id = app.current_school_id() AND id = $1)";
    let member_filter = "m.id = (SELECT feature_membership_id FROM inbox_dispatches WHERE school_id = app.current_school_id() AND id = $1)";
    let scope = scope(intent, member_filter);
    let sql = format!("{scope},
        pending AS MATERIALIZED (
            SELECT d.*, lower(e.language) AS language, e.digit_system::text AS digit_system, e.name_ar, e.name_latin,
                   e.email, e.demo_label, e.membership_id, e.email_enabled, e.push_enabled, e.deadline,
                   e.push_category, e.push_event,
                   dev.kind, dev.destination, dev.p256dh, dev.auth_key,
                   EXISTS (SELECT FROM live_devices other WHERE other.school_id = e.school_id AND other.membership_id = e.membership_id) AS has_push
            FROM inbox_dispatches d
            LEFT JOIN eligible e ON e.school_id = d.school_id AND e.intent_id = d.intent_id AND e.recipient_id = coalesce(d.recipient_id, d.feature_pupil_id, d.feature_membership_id)
              AND e.feature_membership_id IS NOT DISTINCT FROM d.feature_membership_id
            LEFT JOIN live_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id AND dev.membership_id = e.membership_id
            WHERE d.school_id = app.current_school_id() AND d.id = $1 AND d.due_at <= now()
              AND (d.state = 'pending' OR (d.state = 'leased' AND d.leased_until <= now()))
            FOR UPDATE OF d SKIP LOCKED
        ), assessed AS (
            SELECT p.*,
                   p.membership_id IS NOT NULL AND p.attempts < 6
                       AND CASE p.channel WHEN 'push' THEN p.kind IS NOT NULL AND p.push_enabled ELSE p.email_enabled AND NOT p.has_push END AS can_send
            FROM pending p
        ), updated AS (
            UPDATE inbox_dispatches d SET state = CASE WHEN p.can_send THEN 'leased' ELSE 'skipped' END,
                lease_id = CASE WHEN p.can_send THEN $2::uuid END,
                leased_until = CASE WHEN p.can_send THEN now() + interval '2 minutes' END,
                attempts = d.attempts + CASE WHEN p.can_send THEN 1 ELSE 0 END,
                finished_at = CASE WHEN NOT p.can_send THEN now() END,
                outcome = CASE WHEN NOT p.can_send THEN 'ineligible' END
            FROM assessed p WHERE d.school_id = p.school_id AND d.id = p.id
            RETURNING d.id, d.attempts
        ), fallback AS (
            INSERT INTO inbox_dispatches (id, school_id, intent_id, recipient_id, channel)
            SELECT app.uuid_v7(), p.school_id, p.intent_id, p.recipient_id, 'email'
            FROM assessed p JOIN updated u ON u.id = p.id
            WHERE p.channel = 'push' AND p.kind IS NULL AND p.email_enabled AND NOT p.has_push
            ON CONFLICT DO NOTHING RETURNING id
        )
        SELECT p.can_send, p.membership_id, coalesce(p.recipient_id, p.id), u.attempts, p.language, p.digit_system,
               CASE WHEN p.language = 'ar' THEN p.name_ar ELSE coalesce(p.name_latin, p.name_ar) END AS school_name,
               p.email, p.demo_label, p.kind, p.destination, p.p256dh, p.auth_key, p.registration_id,
               (SELECT id FROM fallback), floor(extract(epoch FROM (p.deadline - now())))::integer,
               (SELECT slug FROM job_school) AS school_slug,
               (SELECT name_ar FROM job_school) AS school_name_ar,
               (SELECT name_latin FROM job_school) AS school_name_latin,
               (SELECT palette_id FROM job_school) AS palette_id,
               (SELECT logo_object_key FROM job_school) AS logo_object_key,
               p.push_category, p.push_event,
               p.feature_membership_id IS NOT NULL AS feature
        FROM assessed p JOIN updated u ON u.id = p.id");
    let rows = job
        .tx
        .query_typed(&sql, &[(&dispatch, Type::UUID), (&lease, Type::UUID)])
        .await?;
    let Some(r) = rows.first() else {
        return Ok(Claim {
            target: None,
            fallback: None,
        });
    };
    let target = r.get::<_, bool>(0).then(|| Target {
        dispatch_id: dispatch,
        lease_id: lease,
        membership_id: r.get(1),
        recipient_id: r.get(2),
        feature: r.get("feature"),
        attempts: r.get(3),
        ttl_seconds: u32::try_from(r.get::<_, i32>(15)).unwrap_or(0),
        language: r.get(4),
        digit_system: r.get(5),
        school: r.get(6),
        school_slug: r.get("school_slug"),
        school_name_ar: r.get("school_name_ar"),
        school_name_latin: r.get("school_name_latin"),
        palette_id: r.get("palette_id"),
        logo_object_key: r.get("logo_object_key"),
        email: r.get(7),
        demo_label: r.get(8),
        kind: r.get(9),
        destination: r.get(10),
        p256dh: r.get(11),
        auth: r.get(12),
        registration_id: r.get(13),
        category: r.get::<_, Option<String>>("push_category").unwrap_or_default(),
        event: r.get("push_event"),
    });
    Ok(Claim {
        target,
        fallback: r.get(14),
    })
}

pub async fn store_fingerprint(job: &Job<'_>, target: &Target, digest: &[u8]) -> Result<bool> {
    Ok(job.tx.execute_typed("UPDATE inbox_dispatches SET request_fingerprint = $3 WHERE school_id = app.current_school_id()
        AND id = $1 AND lease_id = $2 AND (request_fingerprint IS NULL OR request_fingerprint = $3)",
        &[(&target.dispatch_id, Type::UUID), (&target.lease_id, Type::UUID), (&digest, Type::BYTEA)]).await? == 1)
}

pub enum Completion {
    Accepted,
    Skipped(&'static str),
    Failed(&'static str),
    Retry(u32),
}

impl Completion {
    /// (state, outcome, retry delay in seconds), shared with staff alerts.
    pub(crate) fn parts(self) -> (&'static str, Option<&'static str>, Option<i32>) {
        match self {
            Completion::Accepted => ("accepted", None, None),
            Completion::Skipped(reason) => ("skipped", Some(reason), None),
            Completion::Failed(reason) => ("failed", Some(reason), None),
            Completion::Retry(after) => (
                "pending",
                Some("retry"),
                Some(i32::try_from(after).unwrap_or(i32::MAX)),
            ),
        }
    }
}

pub async fn finish(job: &Job<'_>, target: &Target, result: Completion) -> Result<()> {
    let (state, reason, delay) = result.parts();
    job.tx.execute_typed("UPDATE inbox_dispatches SET state = $3, outcome = $4, lease_id = NULL, leased_until = NULL,
        due_at = coalesce(now() + make_interval(secs => $5::integer), due_at),
        finished_at = CASE WHEN $3 <> 'pending' THEN now() END
        WHERE school_id = app.current_school_id() AND id = $1 AND lease_id = $2",
        &[
            (&target.dispatch_id, Type::UUID),
            (&target.lease_id, Type::UUID),
            (&state, Type::TEXT),
            (&reason, Type::TEXT),
            (&delay, Type::INT4),
        ]).await?;
    Ok(())
}

pub async fn retire(job: &Job<'_>, registration: Uuid) -> Result<()> {
    job.tx
        .execute_typed(
            "UPDATE inbox_devices SET revoked_at = coalesce(revoked_at, now())
        WHERE school_id = app.current_school_id() AND id = $1",
            &[(&registration, Type::UUID)],
        )
        .await?;
    Ok(())
}

pub async fn recover(job: &Job<'_>) -> Result<(Vec<Uuid>, Vec<Uuid>)> {
    job.tx.execute_typed("DELETE FROM inbox_devices WHERE school_id = app.current_school_id() AND id IN (
        SELECT id FROM inbox_devices WHERE school_id = app.current_school_id()
          AND (revoked_at IS NOT NULL OR expires_at <= now() OR NOT app.inbox_delivery_session(membership_id, session_id, kind = 'demo'))
        ORDER BY id LIMIT 25)", &[]).await?;
    let rows = job.tx.query_typed("SELECT
        ARRAY(SELECT id FROM inbox_alert_intents WHERE school_id = app.current_school_id() AND NOT complete
            AND (feature_ready_at IS NULL OR feature_ready_at <= now())
            ORDER BY created_at, id LIMIT 25),
        ARRAY(SELECT id FROM inbox_dispatches WHERE school_id = app.current_school_id() AND due_at <= now()
            AND (state = 'pending' OR (state = 'leased' AND leased_until <= now())) ORDER BY due_at, id LIMIT 50)", &[]).await?;
    let row = &rows[0];
    Ok((row.get(0), row.get(1)))
}

pub async fn linked_notice(req: &Request<'_>, recipient: Uuid) -> Result<Option<Uuid>> {
    let sql = format!(
        "{}{}
        SELECT id FROM readable WHERE is_recipient AND recipient_id = $1",
        super::access::PUBLISH_SCOPE,
        super::notices::NOTICE_SCOPE
    );
    Ok(req
        .tx
        .query_typed(&sql, &[(&recipient, Type::UUID)])
        .await?
        .first()
        .map(|r| r.get(0)))
}


/// Resolves an opaque dispatch ID for the current membership using the current source audience.
pub async fn linked_feature(req: &Request<'_>, dispatch: Uuid) -> Result<Option<(String, Option<Uuid>)>> {
    let feature = feature_scope("(SELECT intent_id FROM link)", "m.id = app.current_membership_id()", false);
    let sql = format!("WITH job_school AS (
        SELECT s.*, (now() AT TIME ZONE s.timezone)::date AS school_day
        FROM schools s WHERE s.id = app.current_school_id() AND s.status = 'active'
    ), link AS (
        SELECT intent_id, feature_pupil_id FROM inbox_dispatches
        WHERE school_id = app.current_school_id() AND id = $1
          AND feature_membership_id = app.current_membership_id()
    ){feature}
    SELECT a.destination_kind, a.destination_id FROM feature_audience a JOIN link l
      ON a.pupil_id IS NOT DISTINCT FROM l.feature_pupil_id
    ORDER BY a.destination_kind DESC LIMIT 1");
    Ok(req.tx.query_typed(&sql, &[(&dispatch, Type::UUID)]).await?
        .first().map(|r| (r.get(0), r.get(1))))
}
