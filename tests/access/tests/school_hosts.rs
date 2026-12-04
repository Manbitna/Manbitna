//! School host lookup and slug validation (014 T002; FR-001, FR-006).

use access_tests::{TestDb, sqlstate};
use db::context::school_host_id;
use seed::ids;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exact_nonclosed_lookup_grants_no_tenant_context_or_school_rows() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut app = db.app().await;
    let tx = app.transaction().await.unwrap();
    assert_eq!(school_host_id(&tx, "sidr").await.unwrap(), Some(ids::SIDR));
    assert_eq!(school_host_id(&tx, "nour").await.unwrap(), Some(ids::NOUR));
    for slug in ["sid", "demo"] {
        assert_eq!(school_host_id(&tx, slug).await.unwrap(), None);
    }
    for status in ["provisioning", "suspended", "closed"] {
        db.owner
            .execute(
                "UPDATE public.schools SET status = $1::text::public.school_status WHERE id = $2",
                &[&status, &ids::SIDR],
            )
            .await
            .unwrap();
        assert_eq!(
            school_host_id(&tx, "sidr").await.unwrap(),
            (status != "closed").then_some(ids::SIDR),
            "{status}"
        );
    }
    let row = tx
        .query_one(
            "SELECT app.current_school_id(), (SELECT count(*) FROM public.schools)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, Option<Uuid>>(0), None);
    assert_eq!(row.get::<_, i64>(1), 0);
    tx.rollback().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reserved_and_dns_invalid_slug_inserts_and_updates_fail() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let too_long = "a".repeat(41);
    for slug in [
        "demo",
        "staging",
        "send",
        "rsend",
        "www",
        "-school",
        "school-",
        "xn--school",
        "School",
        "school.example",
        "sch_ool",
        "école",
        "ab",
        too_long.as_str(),
    ] {
        for statement in [
            "UPDATE public.schools SET slug = $1 WHERE id = $2",
            "INSERT INTO public.schools (id, slug, name_ar, timezone, currency, palette_id, typeface) \
             SELECT app.uuid_v7(), $1, name_ar, timezone, currency, palette_id, typeface \
               FROM public.schools WHERE id = $2",
        ] {
            let error = db
                .owner
                .execute(statement, &[&slug, &ids::SIDR])
                .await
                .expect_err("invalid school slugs must be refused");
            assert_eq!(
                sqlstate(&error).as_deref(),
                Some("23514"),
                "{slug}: {error}"
            );
        }
    }
}
