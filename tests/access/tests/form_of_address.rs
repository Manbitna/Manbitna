//! A person's form of address (012 FR-019, research R11, R18; T019): who may set it, that it rides on
//! the request actor, that it stays inside its school and that the database holds only `f` or `m`.

use access_tests::{TestDb, sqlstate};
use app::people::{FormOfAddressOutcome, set_form_of_address};
use seed::{ids, students::ids as family};

async fn stored(db: &TestDb, person: uuid::Uuid) -> Option<String> {
    db.owner.query_one("SELECT form_of_address FROM persons WHERE id = $1", &[&person]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_roles_that_edit_people_set_it_and_the_actor_carries_it() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;

    // The director may edit people: saved and audited.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(set_form_of_address(&req, ids::PERSON_SIDR_AMINA, Some("f")).await.unwrap(), FormOfAddressOutcome::Saved);
    req.commit().await.unwrap();
    assert_eq!(stored(&db, ids::PERSON_SIDR_AMINA).await.as_deref(), Some("f"));
    let audited: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE action = 'person.updated' AND entity_id = $1 \
              AND changes ? 'person.form_of_address'",
            &[&ids::PERSON_SIDR_AMINA],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);

    // The next request of that person carries it.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert_eq!(req.actor.form_of_address.as_deref(), Some("f"));

    // A teacher, a guardian and a student cannot edit a person: refused, nothing written.
    assert_eq!(set_form_of_address(&req, ids::PERSON_SIDR_DIRECTOR, Some("f")).await.unwrap(), FormOfAddressOutcome::Refused);
    drop(req);
    for membership in [ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, family::MEMBERSHIP_SIDR_FATIMA] {
        let req = db.act_as(&mut app, membership).await;
        assert_eq!(set_form_of_address(&req, ids::PERSON_SIDR_DIRECTOR, Some("f")).await.unwrap(), FormOfAddressOutcome::Refused, "{membership}");
    }
    assert_eq!(stored(&db, ids::PERSON_SIDR_DIRECTOR).await, None);

    // Another school's director cannot reach a Sidr person.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(set_form_of_address(&req, ids::PERSON_SIDR_DIRECTOR, Some("m")).await.unwrap(), FormOfAddressOutcome::NoSuchPerson);
    drop(req);
    assert_eq!(stored(&db, ids::PERSON_SIDR_DIRECTOR).await, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_database_holds_only_f_or_m() {
    let Some(db) = TestDb::start().await else { return };
    let err = db
        .owner
        .execute("UPDATE persons SET form_of_address = 'x' WHERE id = $1", &[&ids::PERSON_SIDR_AMINA])
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn people_013_omitted_hidden_email_is_unchanged_and_refused_updates_roll_back() {
    use app::people::{ContactOutcome, update_contact};
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(update_contact(&req, ids::PERSON_SIDR_AMINA, Some("changed@example.test"), Some("invalid")).await.unwrap(), ContactOutcome::Invalid(_)));
    drop(req);
    assert_eq!(stored(&db, ids::PERSON_SIDR_AMINA).await, None);
    db.owner.execute("UPDATE permission_grants SET revoked_at=now(), revoked_reason='test' WHERE membership_id=$1 AND permission='contact_visibility'", &[&ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(update_contact(&req, ids::PERSON_SIDR_AMINA, Some("changed@example.test"), Some("f")).await.unwrap(), ContactOutcome::Forbidden));
    drop(req);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(update_contact(&req, ids::PERSON_SIDR_AMINA, None, Some("f")).await.unwrap(), ContactOutcome::Saved));
    req.commit().await.unwrap();
    assert_eq!(stored(&db, ids::PERSON_SIDR_AMINA).await.as_deref(), Some("f"));
    let email: String = db.owner.query_one("SELECT email::text FROM persons WHERE id=$1", &[&ids::PERSON_SIDR_AMINA]).await.unwrap().get(0);
    assert_eq!(email, "amina@example.test");
}
