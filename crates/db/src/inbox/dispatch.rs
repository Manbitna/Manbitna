//! Notification consent and recoverable dispatches. Credential values stay inside the adapter.

use domain::notifications::Category;
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::{Job, Request};
use crate::inbox::{Refusal, commands::reserve};

const SCOPE: &str = include_str!("dispatch_scope.sql");
const FEATURE_SCOPE: &str = include_str!("feature_scope.sql");
/// 064: the changed lessons of a timetable change intent; also read for the line and the link.
pub(crate) const TIMETABLE_CHANGE_SCOPE: &str = include_str!("timetable_change_scope.sql");

fn feature_scope(intent: &str, member_filter: &str, dispatch: bool) -> String {
    use crate::conversations::access::LIVE_ELIGIBLE_RELATIONSHIPS;
    use super::threads::{THREAD_SCOPE, OFFICE_DUTIES, HANDOVER_SCOPE};
    FEATURE_SCOPE
        .replace("TIMETABLE_CHANGE_SCOPE", TIMETABLE_CHANGE_SCOPE)
        .replace("TC_DISPATCH", if dispatch { "true" } else { "false" })
        .replace("FEATURE_INTENT_ID", intent)
        .replace("FEATURE_MEMBER_FILTER", member_filter)
        .replace("FEATURE_DISPATCH", if dispatch { "true" } else { "false" })
        .replace("CONVERSATION_SCOPE", LIVE_ELIGIBLE_RELATIONSHIPS)
        .replace("THREAD_SCOPE", &format!("{THREAD_SCOPE}{OFFICE_DUTIES}{HANDOVER_SCOPE}"))
        .replace("VOICE_ROOM_BASE", crate::voice_lessons::ROOM_BASE)
        .replace("VOICE_RECIPIENT_JOINS", crate::voice_lessons::RECIPIENT_JOINS)
        .replace("VOICE_INVITEE_CURRENT", crate::voice_lessons::INVITEE_CURRENT)
        .replace("VOICE_RECIPIENT_CURRENT", crate::voice_lessons::RECIPIENT_CURRENT)
        .replace("VOICE_HOST_CURRENT", crate::voice_lessons::HOST_CURRENT)
        .replace("VOICE_CLOSED", crate::voice_lessons::CLOSED)
}

fn scope(intent: &str, member_filter: &str) -> String {
    let feature = feature_scope(intent, member_filter, true);
    let notice = SCOPE.replace("DISPATCH_INTENT_ID", intent);
    format!("{notice}{feature},
        eligible AS (
            SELECT n.*, NULL::uuid AS feature_membership_id, NULL::uuid AS feature_pupil_id
            FROM notice_eligible n
            UNION ALL
            SELECT i.id, i.school_id, i.feature_kind, i.deadline, coalesce(a.pupil_id, m.id), m.id,
                   CASE WHEN route.language = ANY (i.enabled_languages) THEN route.language ELSE i.default_language END,
                   i.digit_system, i.name_ar, i.name_latin, route.email,
                   coalesce(person.name_ar, person.name_latin), m.email_enabled, m.push_enabled,
                   i.category, i.event, m.id, a.pupil_id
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
    let rows = req.tx.query_typed("SELECT EXISTS (SELECT FROM notification_email_preferences
                WHERE school_id = app.current_school_id() AND membership_id = $1 AND enabled
                  AND category IN ('essential_notices', 'school_notices')),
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
        for category in [Category::EssentialNotices, Category::SchoolNotices] {
            crate::notifications::set_email_preference(req, category, enabled).await?;
        }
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
    if let Some(kind @ ("suggestion_submission" | "progress" | "activity_reply")) = feature.as_deref() {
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
            SELECT * FROM (
                SELECT e.recipient_id, e.feature_membership_id, e.feature_pupil_id, d.id AS registration_id, d.id AS target_cursor
                FROM eligible e JOIN live_devices d ON d.school_id = e.school_id AND d.membership_id = e.membership_id
                WHERE e.intent_id = $1 AND (e.feature_membership_id IS NULL OR e.push_enabled)
                UNION ALL
                -- 050 FR-005: the email row, whatever push does. Its cursor is the membership, which
                -- two readers about one pupil do not share.
                SELECT e.recipient_id, e.feature_membership_id, e.feature_pupil_id, NULL::uuid, e.membership_id
                FROM eligible e WHERE e.intent_id = $1 AND e.email_enabled
            ) t
            WHERE $2::uuid IS NULL OR (t.recipient_id, t.target_cursor) > ($2, coalesce($3::uuid, '00000000-0000-0000-0000-000000000000'))
            ORDER BY t.recipient_id, t.target_cursor LIMIT ($4 + 1)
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
               (SELECT target_cursor FROM page ORDER BY recipient_id DESC, target_cursor DESC LIMIT 1)");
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
    pub lag_ms: u64,
    pub language: String,
    pub digit_system: String,
    pub school: String,
    pub school_slug: String,
    /// Database code of the recipient's role, for the email's preference link (050).
    pub role: String,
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

pub struct SkippedPush {
    pub dispatch_id: Uuid,
    pub category: String,
    pub event: Option<String>,
    pub role: String,
    pub reason: &'static str,
}

pub struct Claim {
    pub target: Option<Target>,
    pub skipped: Option<SkippedPush>,
}

pub struct PushOpen {
    pub channel: String,
    pub category: String,
    pub event: String,
    pub role: String,
    pub sent_at: Option<chrono::DateTime<chrono::Utc>>,
    pub first_open: bool,
}

/// Records an accepted push open for the caller's active membership (037 FR-033).
/// Returns `None` without mutating anything when the dispatch does not match.
pub async fn record_push_open(
    req: &Request<'_>,
    dispatch_id: Uuid,
    recipient_id: Uuid,
) -> Result<Option<PushOpen>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT channel, category, event, role, sent_at, first_open FROM app.record_push_open($1, $2)",
            &[(&dispatch_id, Type::UUID), (&recipient_id, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| PushOpen {
        channel: r.get(0),
        category: r.get(1),
        event: r.get(2),
        role: r.get(3),
        sent_at: r.get(4),
        first_open: r.get(5),
    }))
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
                   dev.kind, dev.destination, dev.p256dh, dev.auth_key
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
                       AND CASE p.channel WHEN 'push' THEN p.kind IS NOT NULL AND p.push_enabled ELSE p.email_enabled END AS can_send
            FROM pending p
        ), updated AS (
            UPDATE inbox_dispatches d SET state = CASE WHEN p.can_send THEN 'leased' ELSE 'skipped' END,
                lease_id = CASE WHEN p.can_send THEN $2::uuid END,
                leased_until = CASE WHEN p.can_send THEN now() + interval '2 minutes' END,
                attempts = d.attempts + CASE WHEN p.can_send THEN 1 ELSE 0 END,
                device_kind = coalesce(p.kind, d.device_kind),
                finished_at = CASE WHEN NOT p.can_send THEN now() END,
                outcome = CASE WHEN NOT p.can_send THEN 'ineligible' END
            FROM assessed p WHERE d.school_id = p.school_id AND d.id = p.id
            RETURNING d.id, d.attempts
        )
        SELECT p.can_send, p.membership_id, coalesce(p.recipient_id, p.id), u.attempts, p.language, p.digit_system,
               CASE WHEN p.language = 'ar' THEN p.name_ar ELSE coalesce(p.name_latin, p.name_ar) END AS school_name,
               coalesce(p.email, '') AS email, p.demo_label, p.kind, p.destination, p.p256dh, p.auth_key, p.registration_id,
               floor(extract(epoch FROM (p.deadline - now())))::integer,
               (SELECT slug FROM job_school) AS school_slug,
               (SELECT name_ar FROM job_school) AS school_name_ar,
               (SELECT name_latin FROM job_school) AS school_name_latin,
               (SELECT palette_id FROM job_school) AS palette_id,
               (SELECT logo_object_key FROM job_school) AS logo_object_key,
               p.push_category, p.push_event,
               p.feature_membership_id IS NOT NULL AS feature,
               (SELECT m.role::text FROM memberships m WHERE m.school_id = app.current_school_id() AND m.id = p.membership_id) AS role,
               GREATEST(0, floor(extract(epoch FROM (now() - p.due_at)) * 1000))::bigint AS lag_ms,
               p.channel
        FROM assessed p JOIN updated u ON u.id = p.id");
    let rows = job
        .tx
        .query_typed(&sql, &[(&dispatch, Type::UUID), (&lease, Type::UUID)])
        .await?;
    let Some(r) = rows.first() else {
        return Ok(Claim { target: None, skipped: None });
    };
    let can_send: bool = r.get(0);
    if !can_send {
        let is_push = r.get::<_, String>("channel") == "push";
        let skipped = is_push.then(|| SkippedPush {
            dispatch_id: dispatch,
            category: r.get::<_, Option<String>>("push_category").unwrap_or_default(),
            event: r.get("push_event"),
            role: r.get::<_, Option<String>>("role").unwrap_or_default(),
            reason: "ineligible",
        });
        return Ok(Claim { target: None, skipped });
    }
    let target = Some(Target {
        dispatch_id: dispatch,
        lease_id: lease,
        membership_id: r.get(1),
        recipient_id: r.get(2),
        feature: r.get("feature"),
        attempts: r.get(3),
        ttl_seconds: u32::try_from(r.get::<_, i32>(14)).unwrap_or(0),
        lag_ms: u64::try_from(r.get::<_, i64>("lag_ms")).unwrap_or(0),
        language: r.get(4),
        digit_system: r.get(5),
        school: r.get(6),
        school_slug: r.get("school_slug"),
        role: r.get::<_, Option<String>>("role").unwrap_or_default(),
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
    Ok(Claim { target, skipped: None })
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


pub struct AttendanceTarget {
    pub destination: &'static str,
    pub id: Uuid,
    pub date: Option<chrono::NaiveDate>,
}

/// Direct actionable resource for an attendance notice (037 amendment, 2026-12-30).
/// Returns `None` when the notice should remain on its inbox page (e.g. cover withdrawn for substitute).
pub async fn linked_attendance_target(req: &Request<'_>, notice: Uuid) -> Result<Option<AttendanceTarget>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT o.kind::text,
                    (o.payload->>'session_id')::uuid AS session_id,
                    (o.payload->>'absence_id')::uuid AS absence_id,
                    (o.payload->>'student_id')::uuid AS student_id,
                    (o.payload->>'decision_id')::uuid AS decision_id,
                    (a.starts_at AT TIME ZONE s.timezone)::date AS absence_day,
                    EXISTS (SELECT FROM staff st WHERE st.school_id = a.school_id AND st.id = a.staff_id
                            AND st.person_id = app.current_person_id()) AS is_absent_teacher,
                    EXISTS (SELECT FROM cover_assignments ca JOIN staff st ON st.school_id = ca.school_id
                            AND st.id = ca.substitute_staff_id AND st.person_id = app.current_person_id()
                            WHERE ca.school_id = o.school_id AND ca.decision_id = (o.payload->>'decision_id')::uuid) AS is_substitute
             FROM inbox_notices n
             JOIN schools s ON s.id = n.school_id
             JOIN attendance_outbox o ON o.school_id = n.school_id AND o.id = n.attendance_event_id
             LEFT JOIN teacher_absences a ON a.school_id = o.school_id AND a.id = (o.payload->>'absence_id')::uuid
             WHERE n.school_id = app.current_school_id() AND n.id = $1",
            &[(&notice, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let kind: &str = r.get(0);
    let session_id: Option<Uuid> = r.get(1);
    let absence_id: Option<Uuid> = r.get(2);
    let student_id: Option<Uuid> = r.get(3);
    let absence_day: Option<chrono::NaiveDate> = r.get(5);
    let is_absent_teacher: bool = r.get(6);
    let is_substitute: bool = r.get(7);
    let role = req.actor.role;
    let target = match kind {
        "register.reminder" => session_id.map(|id| AttendanceTarget { destination: "register", id, date: None }),
        "cover.decided" if is_substitute => session_id.map(|id| AttendanceTarget { destination: "register", id, date: None }),
        "cover.decided" if is_absent_teacher => absence_id.map(|id| AttendanceTarget { destination: "my_absence", id, date: None }),
        "absence.reported" if role.is_office() => absence_id.map(|id| AttendanceTarget { destination: "office_absence", id, date: absence_day }),
        "absence.reported" if role == domain::Role::Teacher => absence_day.map(|d| AttendanceTarget { destination: "cover_desk", id: absence_id.unwrap_or(notice), date: Some(d) }),
        "absence.confirmed" if is_absent_teacher => absence_id.map(|id| AttendanceTarget { destination: "my_absence", id, date: None }),
        "absence.withdrawn" if is_absent_teacher => absence_id.map(|id| AttendanceTarget { destination: "my_absence", id, date: None }),
        "attendance.visible" | "attendance.arrived" if role == domain::Role::Guardian => {
            student_id.map(|id| AttendanceTarget { destination: "family_attendance", id, date: None })
        }
        _ => None,
    };
    Ok(target)
}

/// Returns the pending feature alert intent id written for a source row (e.g. a payment) in this transaction.
pub async fn feature_intent_for_source(req: &Request<'_>, source_table: &str, source_id: Uuid) -> Result<Option<Uuid>> {
    Ok(req
        .tx
        .query_typed(
            "SELECT i.id FROM inbox_feature_sources f
             JOIN inbox_alert_intents i ON i.school_id = f.school_id AND i.id = f.intent_id
             WHERE f.school_id = app.current_school_id() AND f.source_table = $1 AND f.source_id = $2 AND NOT i.complete
             ORDER BY i.created_at DESC LIMIT 1",
            &[(&source_table, Type::TEXT), (&source_id, Type::UUID)],
        )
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

/// Records the start alert in the same transaction that activates a live voice lesson.
pub async fn voice_started(req: &Request<'_>, lesson: Uuid) -> Result<Option<Uuid>> {
    let rows = req.tx.query_typed(
        "WITH intent AS (
             INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at, event, category, actor_id)
             VALUES (app.uuid_v7(), app.current_school_id(), 1, 'publication', 'voice_lesson',
                     statement_timestamp(), 'voice_lesson_started', 'voice_lessons', app.current_membership_id())
             RETURNING school_id, id
         ), source AS (
             INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id)
             SELECT school_id, id, 'voice_lessons', $1 FROM intent RETURNING intent_id
         ) SELECT intent_id FROM source",
        &[(&lesson, Type::UUID)],
    ).await?;
    Ok(rows.first().map(|row| row.get(0)))
}

pub async fn linked_feature_pupil(req: &Request<'_>, dispatch: Uuid) -> Result<Option<Uuid>> {
    Ok(req.tx.query_typed(
        "SELECT feature_pupil_id FROM inbox_dispatches WHERE school_id = app.current_school_id()
         AND id = $1 AND feature_membership_id = app.current_membership_id()",
        &[(&dispatch, Type::UUID)],
    ).await?.first().and_then(|row| row.get(0)))
}

pub struct VoiceAlertWords {
    pub pupil: String,
    pub group: String,
    pub teacher: String,
    pub host_membership: Uuid,
}

pub async fn voice_alert_words(job: &Job<'_>, dispatch: Uuid) -> Result<Option<VoiceAlertWords>> {
    let rows = job.tx.query_typed(
        "SELECT coalesce(p.name_ar, p.name_latin, ''), g.label, coalesce(h.name_ar, h.name_latin, ''), l.host_membership_id
         FROM inbox_dispatches d JOIN inbox_feature_sources f
            ON (d.school_id, d.intent_id) = (f.school_id, f.intent_id) AND f.source_table = 'voice_lessons'
         JOIN voice_lessons l ON (l.school_id, l.id) = (f.school_id, f.source_id)
         JOIN groups g ON (g.school_id, g.id) = (l.school_id, l.group_id)
         JOIN persons h ON (h.school_id, h.id) = (l.school_id, l.host_person_id)
         JOIN students s ON (s.school_id, s.id) = (d.school_id, d.feature_pupil_id)
         JOIN persons p ON (p.school_id, p.id) = (s.school_id, s.person_id)
         WHERE d.school_id = app.current_school_id() AND d.id = $1",
        &[(&dispatch, Type::UUID)],
    ).await?;
    Ok(rows.first().map(|r| VoiceAlertWords { pupil: r.get(0), group: r.get(1), teacher: r.get(2), host_membership: r.get(3) }))
}
