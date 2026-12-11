//! Family contact attempts: `contact_visibility` gating, `tel:` URI only, number reference never
//! digits stored, `guardian_link_ended`, idempotent `client_id`, outcome set once, audit without
//! digits, tenant isolation (feature 004 US6 T133; V26; FR-024; research R13, R17).

use crate::common;

use access_tests::attendance::Who;
use access_tests::new_id;
use axum::http::{Method, StatusCode};
use common::AttendanceSite;
use seed::ids;
use seed::students::ids as st;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_contact_enforces_permission_idempotency_ended_link_and_no_stored_digits() {
    let Some(site) = AttendanceSite::start().await else { return };

    // Administrator WITHOUT contact_visibility (Yusuf) is refused 403 and gets NO numbers.
    assert_eq!(
        site.api(Who::Yusuf, Method::GET, &format!("/students/{}/contact-attempts", st::STUDENT_AMINE), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.api(
            Who::Yusuf,
            Method::POST,
            &format!("/students/{}/contact-attempts", st::STUDENT_AMINE),
            Some(json!({
                "client_id": new_id(),
                "guardian_id": st::GUARDIAN_FATIMA,
                "purpose": "absence_follow_up"
            })),
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // Other school (Nour) gets 404 for Sidr's student.
    assert_eq!(
        site.api(Who::NourDirector, Method::GET, &format!("/students/{}/contact-attempts", st::STUDENT_AMINE), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Administrator WITH contact_visibility (DeskAdmin) lists guardians in priority order WITHOUT phone numbers.
    let opts = site
        .api(Who::DeskAdmin, Method::GET, &format!("/students/{}/contact-attempts", st::STUDENT_AMINE), None)
        .await;
    assert_eq!(opts.status, StatusCode::OK, "{}", opts.body);
    let oj = opts.json();
    let gs = oj["guardians"].as_array().unwrap();
    assert!(!gs.is_empty());
    assert!(gs[0].get("tel").is_none() && gs[0].get("number_e164").is_none());

    // Ended guardian link (Khadija / GUARDIAN_FORMER) -> 409 guardian_link_ended!
    let ended = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/students/{}/contact-attempts", st::STUDENT_AMINE),
            Some(json!({
                "client_id": new_id(),
                "guardian_id": st::GUARDIAN_FORMER,
                "purpose": "absence_follow_up"
            })),
        )
        .await;
    assert_eq!(ended.status, StatusCode::CONFLICT, "{}", ended.body);
    assert_eq!(ended.json()["code"], "guardian_link_ended");

    // Start attempt with client_id -> 201 with tel: URI; replay with same client_id -> 200 idempotent!
    let cid = new_id();
    let payload = json!({
        "client_id": cid,
        "guardian_id": st::GUARDIAN_FATIMA,
        "purpose": "absence_follow_up"
    });
    let s1 = site
        .api(Who::DeskAdmin, Method::POST, &format!("/students/{}/contact-attempts", st::STUDENT_AMINE), Some(payload.clone()))
        .await;
    assert_eq!(s1.status, StatusCode::CREATED, "{}", s1.body);
    let tel = s1.json()["tel"].as_str().unwrap().to_string();
    assert!(tel.starts_with("tel:+"), "tel URI expected: {tel}");

    let s2 = site
        .api(Who::DeskAdmin, Method::POST, &format!("/students/{}/contact-attempts", st::STUDENT_AMINE), Some(payload))
        .await;
    assert_eq!(s2.status, StatusCode::OK, "{}", s2.body);
    assert_eq!(s2.json()["attempt"]["id"], cid.to_string());

    // Record outcome once -> 200; second time -> 409 outcome_already_recorded!
    let o1 = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/contact-attempts/{cid}/outcome"),
            Some(json!({ "outcome": "no_answer", "note": "لم يرد على الاتصال الأول" })),
        )
        .await;
    assert_eq!(o1.status, StatusCode::OK, "{}", o1.body);
    assert_eq!(o1.json()["outcome"], "no_answer");

    let o2 = site
        .api(
            Who::DeskAdmin,
            Method::POST,
            &format!("/contact-attempts/{cid}/outcome"),
            Some(json!({ "outcome": "reached" })),
        )
        .await;
    assert_eq!(o2.status, StatusCode::CONFLICT, "{}", o2.body);
    assert_eq!(o2.json()["code"], "outcome_already_recorded");

    // Audit event contact.attempted carries NO phone number digits.
    let audit_changes: serde_json::Value = site
        .db
        .owner
        .query_one("SELECT changes FROM audit_events WHERE school_id = $1 AND action = 'contact.attempted' AND entity_id = $2", &[&ids::SIDR, &cid])
        .await
        .unwrap()
        .get(0);
    let raw = audit_changes.to_string();
    assert!(!raw.contains(&tel[4..]), "audit event must never store phone digits: {raw}");
}
