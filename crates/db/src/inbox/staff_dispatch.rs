//! Delivery of staff alerts (037 T053; Foundation 038–040, 2026-12-20) on the inbox push queue:
//! fan out to the recipient's live devices, then claim, send and finish like an inbox dispatch.
//! A push row per device and, when its own switch is on, one email row (050). A mandatory category
//! ignores the in-app push preference; an optional one honours it at claim time.

use tokio_postgres::types::Type;
use uuid::Uuid;

use super::dispatch::{Claim, Completion, SkippedPush, Target};
use crate::Result;
use crate::context::Job;

const SCOPE: &str = include_str!("dispatch_scope.sql");

/// Creates one dispatch per live device of the recipient, or one finished row when there is none,
/// so an alert is fanned out once. Returns the dispatches to send.
pub async fn expand(job: &Job<'_>, alert: Uuid) -> Result<Vec<Uuid>> {
    let scope = SCOPE.replace("DISPATCH_INTENT_ID", "NULL::uuid"); // a staff alert has no intent
    let sql = format!("{scope},
        alert AS MATERIALIZED (
            SELECT a.* FROM staff_alerts a JOIN job_school s ON s.id = a.school_id
            WHERE a.id = $1 AND a.created_at > now() - interval '23 hours'
              AND NOT EXISTS (SELECT FROM staff_alert_dispatches d WHERE d.school_id = a.school_id AND d.alert_id = a.id)
        ), devices AS MATERIALIZED (
            SELECT a.id AS alert_id, dev.id AS registration_id
            FROM alert a JOIN live_devices dev ON dev.school_id = a.school_id AND dev.membership_id = a.membership_id
        ), inserted AS (
            INSERT INTO staff_alert_dispatches (id, school_id, alert_id, target_id, registration_id)
            SELECT app.uuid_v7(), app.current_school_id(), alert_id, registration_id, registration_id FROM devices
            ON CONFLICT DO NOTHING RETURNING id
        ), no_destination AS (
            INSERT INTO staff_alert_dispatches (id, school_id, alert_id, state, finished_at, outcome)
            SELECT app.uuid_v7(), app.current_school_id(), a.id, 'skipped', now(), 'no_destination'
            FROM alert a WHERE NOT EXISTS (SELECT FROM devices)
            ON CONFLICT DO NOTHING
        ), mail AS (
            INSERT INTO staff_alert_dispatches (id, school_id, alert_id, channel)
            SELECT app.uuid_v7(), app.current_school_id(), a.id, 'email'
            FROM alert a JOIN notification_email_preferences p ON p.school_id = a.school_id
              AND p.membership_id = a.membership_id AND p.category = a.category AND p.enabled
            ON CONFLICT DO NOTHING RETURNING id
        )
        SELECT ARRAY(SELECT id FROM inserted UNION ALL SELECT id FROM mail ORDER BY id)");
    let rows = job.tx.query_typed(&sql, &[(&alert, Type::UUID)]).await?;
    Ok(rows[0].get(0))
}

/// Leases a due dispatch. `None` when it is not due, already taken, or no longer allowed (ended
/// membership, optional category switched off, lost device, expired): then it is finished as skipped.
pub async fn claim(job: &Job<'_>, dispatch: Uuid, lease: Uuid) -> Result<Claim> {
    let scope = SCOPE.replace("DISPATCH_INTENT_ID", "NULL::uuid"); // a staff alert has no intent
    let sql = format!("{scope},
        pending AS MATERIALIZED (
            SELECT d.*, m.role::text AS role, a.membership_id, a.category, a.event, a.created_at + interval '23 hours' AS deadline,
                   CASE WHEN lower(route.language) = ANY (s.enabled_languages) THEN lower(route.language)
                        ELSE s.default_language END AS language,
                   s.digit_system::text AS digit_system, s.name_ar, s.name_latin, s.slug, s.palette_id, s.logo_object_key,
                   coalesce(p.name_ar, p.name_latin) AS demo_label, dev.kind, dev.destination, dev.p256dh, dev.auth_key,
                   coalesce(route.email, '') AS email,
                   m.id IS NOT NULL AND CASE d.channel
                       WHEN 'email' THEN coalesce(mail.enabled, false)
                       ELSE (a.category IN ('essential_notices', 'cover_action', 'urgent_presence_requests')
                           OR coalesce(pref.enabled, true))
                           AND (dev.kind IS DISTINCT FROM 'web_push' OR app.staff_web_alert_allowed(a.id))
                   END AS allowed
            FROM staff_alert_dispatches d
            JOIN staff_alerts a ON a.school_id = d.school_id AND a.id = d.alert_id
            JOIN job_school s ON s.id = d.school_id
            LEFT JOIN memberships m ON m.school_id = a.school_id AND m.id = a.membership_id AND m.status = 'active'
                AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                AND daterange(m.starts_on, m.ends_on) @> s.school_day
            LEFT JOIN persons p ON p.school_id = a.school_id AND p.id = m.person_id
            LEFT JOIN LATERAL app.inbox_delivery_account(a.membership_id) route ON m.id IS NOT NULL
            LEFT JOIN notification_preferences pref ON pref.school_id = a.school_id
                AND pref.membership_id = a.membership_id AND pref.category = a.category
            LEFT JOIN notification_email_preferences mail ON mail.school_id = a.school_id
                AND mail.membership_id = a.membership_id AND mail.category = a.category
            LEFT JOIN live_devices dev ON dev.school_id = d.school_id AND dev.id = d.registration_id
                AND dev.membership_id = a.membership_id
            WHERE d.school_id = app.current_school_id() AND d.id = $1 AND d.due_at <= now()
              AND (d.state = 'pending' OR (d.state = 'leased' AND d.leased_until <= now()))
            FOR UPDATE OF d SKIP LOCKED
        ), assessed AS (
            SELECT p.*, p.allowed AND (p.channel = 'email' OR p.kind IS NOT NULL) AND p.attempts < 6 AND p.deadline > now() AS can_send
            FROM pending p
        ), updated AS (
            UPDATE staff_alert_dispatches d SET state = CASE WHEN p.can_send THEN 'leased' ELSE 'skipped' END,
                lease_id = CASE WHEN p.can_send THEN $2::uuid END,
                leased_until = CASE WHEN p.can_send THEN now() + interval '2 minutes' END,
                attempts = d.attempts + CASE WHEN p.can_send THEN 1 ELSE 0 END,
                device_kind = coalesce(p.kind, d.device_kind),
                finished_at = CASE WHEN NOT p.can_send THEN now() END,
                outcome = CASE WHEN NOT p.can_send THEN 'ineligible' END
            FROM assessed p WHERE d.school_id = p.school_id AND d.id = p.id
            RETURNING d.id, d.attempts
        )
        SELECT p.can_send, p.membership_id, p.alert_id, u.attempts, p.language, p.digit_system,
               CASE WHEN p.language = 'ar' THEN p.name_ar ELSE coalesce(p.name_latin, p.name_ar) END AS school_name,
               p.demo_label, p.kind, p.destination, p.p256dh, p.auth_key, p.registration_id,
               floor(extract(epoch FROM (p.deadline - now())))::integer AS ttl,
               p.slug, p.name_ar, p.name_latin, p.palette_id, p.logo_object_key, p.category, p.event, p.email, p.role,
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
    if !r.get::<_, bool>(0) {
        let is_push = r.get::<_, String>("channel") == "push";
        let skipped = is_push.then(|| SkippedPush {
            dispatch_id: dispatch,
            category: r.get(19),
            event: r.get(20),
            role: r.get::<_, Option<String>>("role").unwrap_or_default(),
            reason: "ineligible",
        });
        return Ok(Claim { target: None, skipped });
    }
    Ok(Claim {
        target: Some(Target {
            dispatch_id: dispatch,
            lease_id: lease,
            membership_id: r.get(1),
            // The push locator names the alert (staff-alert-carrier.md "Deep link").
            recipient_id: r.get(2),
            feature: false,
            attempts: r.get(3),
            ttl_seconds: u32::try_from(r.get::<_, i32>(13)).unwrap_or(0),
            lag_ms: u64::try_from(r.get::<_, i64>("lag_ms")).unwrap_or(0),
            language: r.get(4),
            digit_system: r.get(5),
            school: r.get(6),
            school_slug: r.get(14),
            role: r.get::<_, Option<String>>("role").unwrap_or_default(),
            school_name_ar: r.get(15),
            school_name_latin: r.get(16),
            palette_id: r.get(17),
            logo_object_key: r.get(18),
            email: r.get(21),
            demo_label: r.get::<_, Option<String>>(7).unwrap_or_default(),
            kind: r.get(8),
            destination: r.get(9),
            p256dh: r.get(10),
            auth: r.get(11),
            registration_id: r.get(12),
            category: r.get(19),
            event: r.get(20),
        }),
        skipped: None,
    })
}

pub async fn finish(job: &Job<'_>, target: &Target, result: Completion) -> Result<()> {
    let (state, reason, delay) = result.parts();
    job.tx.execute_typed("UPDATE staff_alert_dispatches SET state = $3, outcome = $4, lease_id = NULL, leased_until = NULL,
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

pub async fn store_fingerprint(job: &Job<'_>, target: &Target, digest: &[u8]) -> Result<bool> {
    Ok(job.tx.execute_typed("UPDATE staff_alert_dispatches SET request_fingerprint = $3 WHERE school_id = app.current_school_id()
        AND id = $1 AND lease_id = $2 AND (request_fingerprint IS NULL OR request_fingerprint = $3)",
        &[(&target.dispatch_id, Type::UUID), (&target.lease_id, Type::UUID), (&digest, Type::BYTEA)]).await? == 1)
}

/// Alerts not yet fanned out and dispatches due, for the sweep.
pub async fn recover(job: &Job<'_>) -> Result<(Vec<Uuid>, Vec<Uuid>)> {
    let rows = job.tx.query_typed("SELECT
        ARRAY(SELECT a.id FROM staff_alerts a WHERE a.school_id = app.current_school_id()
            AND a.created_at > now() - interval '23 hours'
            AND NOT EXISTS (SELECT FROM staff_alert_dispatches d WHERE d.school_id = a.school_id AND d.alert_id = a.id)
            ORDER BY a.created_at, a.id LIMIT 25),
        ARRAY(SELECT id FROM staff_alert_dispatches WHERE school_id = app.current_school_id() AND due_at <= now()
            AND (state = 'pending' OR (state = 'leased' AND leased_until <= now())) ORDER BY due_at, id LIMIT 50)", &[]).await?;
    let row = &rows[0];
    Ok((row.get(0), row.get(1)))
}
