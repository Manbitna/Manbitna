//! School settings (feature 001 T051; FR-003, FR-020; data-model.md School, Campus).
//!
//! The rules live in `domain::settings` (what a person may choose) and in the database (what a row
//! may hold, and who may change it). These tests drive both the way the application does: the
//! director's request validates with `domain::settings::apply`, saves with `db::settings::update`
//! and is audited in the same transaction. They also go around the validation, straight at the
//! database, to show the database does not rely on it.

use access_tests::{TestDb, new_id, sqlstate};
use db::context::Request;
use db::settings::{CampusError, add_campus, archive_campus, list_campuses, set_logo, settings_of, update};
use domain::settings::{Settings, SettingsUpdate, apply};
use seed::ids;
use serde_json::json;
use uuid::Uuid;

fn current(req: &Request<'_>) -> Settings {
    settings_of(&req.actor.school)
}

/// The `settings.updated` events of a school, oldest first: (changes, actor membership).
async fn settings_events(db: &TestDb, school: Uuid) -> Vec<(serde_json::Value, Option<Uuid>)> {
    db.owner
        .query(
            "SELECT changes, actor_membership_id FROM audit_events \
              WHERE school_id = $1 AND action = 'settings.updated' ORDER BY occurred_at, id",
            &[&school],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

async fn row(db: &TestDb, school: Uuid) -> tokio_postgres::Row {
    db.owner
        .query_one(
            "SELECT name_ar, palette_id, typeface, timezone, weekend_days, enabled_languages, default_language, \
                    phone_region, currency, currency_minor_units, logo_object_key, contact_phone, contact_email \
               FROM schools WHERE id = $1",
            &[&school],
        )
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_catalog_palettes_are_accepted_and_the_typeface_is_never_changed() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let school = current(&req);

    // Every offered palette is accepted; the stored typeface rides along untouched (012 R13).
    for p in design::PALETTES.iter().filter(|p| p.offered) {
        let u = SettingsUpdate { palette_id: Some(p.id.into()), ..Default::default() };
        let out = apply(&school, &u).unwrap();
        assert_eq!((out.palette_id.as_str(), out.typeface.as_str()), (p.id, "readex_pro"));
    }
    // Anything else is refused with the Arabic message's id, and nothing reaches the database.
    for bad in ["#1D5C4A", "hot-pink", "SIDR", "ink", ""] {
        let u = SettingsUpdate { palette_id: Some(bad.into()), ..Default::default() };
        assert_eq!(apply(&school, &u).unwrap_err().get("palette_id"), Some(&"validation-palette-not-offered"), "{bad}");
    }
    drop(req);
    let r = row(&db, ids::SIDR).await;
    assert_eq!((r.get::<_, String>("palette_id"), r.get::<_, String>("typeface")), ("sidr".into(), "readex_pro".into()));
    assert!(settings_events(&db, ids::SIDR).await.is_empty(), "a refused change is not recorded as a change");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_valid_iana_zone_weekend_days_and_languages_are_enforced_in_rules_and_in_the_database() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let school = current(&req);

    // Rules: an unknown zone, four weekend days and a default language that is not enabled.
    let zone = SettingsUpdate { timezone: Some("Mars/Olympus".into()), ..Default::default() };
    assert_eq!(apply(&school, &zone).unwrap_err().get("timezone"), Some(&"validation-timezone-unsupported"));
    let days = SettingsUpdate { weekend_days: Some(vec![4, 5, 6, 7]), ..Default::default() };
    assert_eq!(apply(&school, &days).unwrap_err().get("weekend_days"), Some(&"validation-weekend-days"));
    let langs = SettingsUpdate { enabled_languages: Some(vec!["fr".into()]), ..Default::default() };
    assert_eq!(apply(&school, &langs).unwrap_err().get("default_language"), Some(&"validation-language-not-enabled"));
    let region = SettingsUpdate { phone_region: Some("dz".into()), ..Default::default() };
    assert_eq!(apply(&school, &region).unwrap_err().get("phone_region"), Some(&"validation-phone-region-invalid"));
    drop(req);

    // The database: the same rules hold for a writer that skips the validation. 22023 is the
    // timezone trigger, 23514 a CHECK. Each statement runs in a request of its own, because a
    // failed statement aborts its transaction.
    for (sql, code) in [
        ("UPDATE schools SET timezone = 'Mars/Olympus'", "22023"),
        ("UPDATE schools SET weekend_days = '{4,5,6,7}'", "23514"),
        ("UPDATE schools SET weekend_days = '{5,5}'", "23514"),
        ("UPDATE schools SET weekend_days = '{0}'", "23514"),
        ("UPDATE schools SET enabled_languages = '{fr}'", "23514"),
        ("UPDATE schools SET phone_region = 'dz'", "23514"),
        ("UPDATE schools SET typeface = 'comic_sans'", "23514"),
    ] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = req.tx.batch_execute(sql).await.expect_err(sql);
        assert_eq!(sqlstate(&err).as_deref(), Some(code), "{sql}: {err}");
    }
    let r = row(&db, ids::SIDR).await;
    assert_eq!(r.get::<_, String>("timezone"), "Africa/Algiers");
    assert_eq!(r.get::<_, Vec<i16>>("weekend_days"), vec![5, 6]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_change_is_audited_once_with_the_fields_that_changed() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let new = apply(
        &current(&req),
        &SettingsUpdate {
            name_ar: Some("مدرسة السدر الجديدة".into()),
            palette_id: Some("nour".into()),
            timezone: Some("Europe/Paris".into()),
            weekend_days: Some(vec![6, 7]),
            digit_system: Some("arab".into()),
            month_names: Some("mashreq".into()),
            calendar_display: Some("gregorian".into()),
            default_language: Some("fr".into()),
            enabled_languages: Some(vec!["ar".into(), "fr".into(), "en".into()]),
            phone_region: Some("FR".into()),
            currency: Some("EUR".into()),
            contact_phone: Some(Some("+213 21 23 45 67".into())),
            contact_email: Some(Some("bureau@sidr.example.test".into())),
            ..Default::default()
        },
    )
    .unwrap();
    let changed = update(&req, &new).await.unwrap();
    assert!(changed.contains(&"palette_id") && changed.contains(&"timezone") && !changed.contains(&"typeface"));
    req.commit().await.unwrap();

    let r = row(&db, ids::SIDR).await;
    assert_eq!(r.get::<_, String>("name_ar"), "مدرسة السدر الجديدة");
    assert_eq!((r.get::<_, String>("palette_id"), r.get::<_, String>("typeface")), ("nour".into(), "readex_pro".into()));
    assert_eq!(r.get::<_, String>("timezone"), "Europe/Paris");
    assert_eq!(r.get::<_, Vec<i16>>("weekend_days"), vec![6, 7]);
    assert_eq!(r.get::<_, Vec<String>>("enabled_languages"), vec!["ar", "fr", "en"]);
    assert_eq!(r.get::<_, String>("default_language"), "fr");
    assert_eq!(r.get::<_, i16>("currency_minor_units"), 2);

    let events = settings_events(&db, ids::SIDR).await;
    assert_eq!(events.len(), 1, "one event per save");
    let (changes, actor) = &events[0];
    assert_eq!(*actor, Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(changes["palette_id"], json!(["sidr", "nour"]));
    assert!(changes.get("typeface").is_none(), "the typeface is never changed (012 research R13)");
    assert_eq!(changes["weekend_days"], json!([[5, 6], [6, 7]]));
    assert_eq!(changes["name_ar"], json!(["مدرسة السدر", "مدرسة السدر الجديدة"]));
    assert!(changes.get("slug").is_none() && changes.get("logo_object_key").is_none());
    // Contact data is in the trail only redacted.
    let text = changes.to_string();
    assert!(!text.contains("+213") && !text.contains("bureau@"), "{text}");
    assert_eq!(changes["contact_phone"], json!([null, "…4567"]));
    assert_eq!(changes["contact_email"], json!([null, "…@sidr.example.test"]));

    // Saving what is already saved changes nothing and leaves no event.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(update(&req, &current(&req)).await.unwrap().is_empty());
    req.commit().await.unwrap();
    assert_eq!(settings_events(&db, ids::SIDR).await.len(), 1);

    // A change of the logo is a change too, with the key it replaced.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(set_logo(&req, Some("sidr-key-1.png")).await.unwrap(), None);
    req.commit().await.unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(set_logo(&req, Some("sidr-key-2.png")).await.unwrap().as_deref(), Some("sidr-key-1.png"));
    assert_eq!(set_logo(&req, Some("sidr-key-2.png")).await.unwrap(), None, "same key: nothing to do");
    req.commit().await.unwrap();
    let events = settings_events(&db, ids::SIDR).await;
    assert_eq!(events.len(), 3);
    assert_eq!(events[2].0["logo_object_key"], json!(["sidr-key-1.png", "sidr-key-2.png"]));
    assert_eq!(row(&db, ids::SIDR).await.get::<_, Option<String>>("logo_object_key").as_deref(), Some("sidr-key-2.png"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_director_or_an_administrator_with_manage_roles_can_change_settings() {
    let Some(db) = TestDb::start().await else { return };
    let new_name = |req: &Request<'_>| {
        apply(&current(req), &SettingsUpdate { name_ar: Some("اسم لا يجب أن يُحفظ".into()), ..Default::default() }).unwrap()
    };
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_YUSUF] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, membership).await;
        let new = new_name(&req);
        assert!(update(&req, &new).await.is_err(), "{membership} must not change the school");
        assert!(set_logo(&req, Some("x.png")).await.is_err(), "{membership} must not change the logo");
    }
    let r = row(&db, ids::SIDR).await;
    assert_eq!(r.get::<_, String>("name_ar"), "مدرسة السدر");
    assert_eq!(r.get::<_, Option<String>>("logo_object_key"), None);
    assert!(settings_events(&db, ids::SIDR).await.is_empty());

    // An administrator who holds manage_roles can.
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES ($1, $2, $3, 'manage_roles', $4, 'test')",
            &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let new = new_name(&req);
    assert_eq!(update(&req, &new).await.unwrap(), vec!["name_ar"]);
    req.commit().await.unwrap();
    assert_eq!(settings_events(&db, ids::SIDR).await[0].1, Some(ids::MEMBERSHIP_SIDR_YUSUF));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_school_only_ever_changes_itself() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let new = apply(
        &current(&req),
        &SettingsUpdate { palette_id: Some("layl".into()), ..Default::default() },
    )
    .unwrap();
    update(&req, &new).await.unwrap();
    // Even with the other school's id written by hand, the policy only lets Nour's own row through.
    let hit = req
        .tx
        .execute("UPDATE schools SET name_ar = 'x' WHERE id = $1", &[&ids::SIDR])
        .await
        .unwrap();
    assert_eq!(hit, 0);
    req.commit().await.unwrap();

    let nour = row(&db, ids::NOUR).await;
    assert_eq!((nour.get::<_, String>("palette_id"), nour.get::<_, String>("typeface")), ("layl".into(), "rubik".into()));
    let sidr = row(&db, ids::SIDR).await;
    assert_eq!((sidr.get::<_, String>("palette_id"), sidr.get::<_, String>("typeface")), ("sidr".into(), "readex_pro".into()));
    assert_eq!(sidr.get::<_, String>("name_ar"), "مدرسة السدر");
    assert_eq!(settings_events(&db, ids::NOUR).await.len(), 1);
    assert!(settings_events(&db, ids::SIDR).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn campuses_are_per_school_unique_among_active_and_audited() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let seeded = list_campuses(&req.tx).await.unwrap();
    assert_eq!(seeded.len(), 1, "only Sidr's own campus is visible");
    assert_eq!(seeded[0].name, "المقر الرئيسي");

    let east = new_id();
    let campus = add_campus(&req, east, "الفرع الشرقي").await.unwrap();
    assert_eq!((campus.id, campus.name.as_str()), (east, "الفرع الشرقي"));
    assert!(matches!(add_campus(&req, new_id(), "الفرع الشرقي").await, Err(CampusError::NameTaken)));
    // The other school may use the same name: uniqueness is per school.
    req.commit().await.unwrap();
    let mut app = db.app().await;
    let nour = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(add_campus(&nour, new_id(), "الفرع الشرقي").await.is_ok());
    nour.commit().await.unwrap();

    // Archive, then the name is free again; an archived or unknown campus cannot be archived twice.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let reason = "انتهى العمل في هذا المقر";
    assert!(matches!(archive_campus(&req, east, " ").await, Err(CampusError::InvalidReason(_))));
    let archived = archive_campus(&req, east, reason).await.unwrap();
    assert!(archived.archived_at.is_some());
    assert!(matches!(archive_campus(&req, east, reason).await, Err(CampusError::NotFound)));
    assert!(matches!(archive_campus(&req, ids::CAMPUS_NOUR, reason).await, Err(CampusError::NotFound)), "another school's campus");
    let east_again = new_id();
    assert!(add_campus(&req, east_again, "الفرع الشرقي").await.is_ok());
    let all = list_campuses(&req.tx).await.unwrap();
    assert_eq!(all.len(), 3);
    assert!(all[..2].iter().all(|c| c.archived_at.is_none()) && all[2].archived_at.is_some(), "active first");
    req.commit().await.unwrap();

    let archived_reason: String = db.owner.query_one("SELECT reason FROM audit_events WHERE entity_id=$1 AND action='campus.archived'", &[&east]).await.unwrap().get(0);
    assert_eq!(archived_reason, reason);
    let events: Vec<(String, Uuid)> = db
        .owner
        .query(
            "SELECT action, school_id FROM audit_events WHERE action LIKE 'campus.%' ORDER BY occurred_at, id",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let sidr_events: Vec<&str> = events.iter().filter(|(_, s)| *s == ids::SIDR).map(|(a, _)| a.as_str()).collect();
    assert_eq!(sidr_events, ["campus.created", "campus.archived", "campus.created"]);
    assert_eq!(events.iter().filter(|(_, s)| *s == ids::NOUR).count(), 1);

    // A teacher and an administrator without manage_roles can read campuses but not add or archive
    // one: the database refuses even if the application's policy were skipped.
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_TEACHER, ids::MEMBERSHIP_SIDR_YUSUF] {
        let mut app = db.app().await;
        let req = db.act_as(&mut app, membership).await;
        assert_eq!(list_campuses(&req.tx).await.unwrap().len(), 3, "reading is open to the school's roles");
        assert!(matches!(add_campus(&req, new_id(), "فرع لا يجب أن يُنشأ").await, Err(CampusError::Db(_))), "{membership}");
        drop(req);
        let mut app = db.app().await;
        let req = db.act_as(&mut app, membership).await;
        assert!(matches!(archive_campus(&req, east_again, reason).await, Err(CampusError::NotFound)), "{membership}: no row is visible to update");
    }
}
