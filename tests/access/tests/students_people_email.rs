//! 001's people list and a guardian's email (feature 002 T051, T062; FR-012; data-model.md
//! `Guardian.person_id`): a guardian's email is contact data. The list marks who is a guardian
//! (`PersonEntry::is_guardian`: a guardian membership **or** a guardian record, which enrolment
//! makes without any account), the pages and the API leave the email out unless the viewer holds
//! `contact_visibility`, and the list's own search does not match a guardian's email for a viewer
//! without it, so the search cannot be used to find out an address.
//!
//! The rendering (the `email` key absent, the page without the address) is asserted over the router
//! in `crates/app/tests/students_us2.rs`; here the data the rule keys on.

use access_tests::TestDb;
use db::persons::{Audience, PeopleQuery, list_people};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

async fn find(db: &TestDb, membership: Uuid, q: &str) -> Vec<db::persons::PersonEntry> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    list_people(&req.tx, &PeopleQuery { q: Some(q.to_string()), role: None, status: None, audience: Audience::Guardians, insured: None, limit: 50, offset: 0, filter: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_is_a_membership_or_a_record_and_the_list_says_so() {
    let Some(db) = TestDb::start().await else { return };
    // فاطمة holds a guardian membership; حكيم has only a guardian record (enrolment made it, no account).
    db.owner.execute("UPDATE persons SET email = 'hakim.belaid@example.test' WHERE name_ar = 'حكيم بلعيد'", &[]).await.unwrap();
    let fatima = find(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "Fatima Benali").await;
    assert_eq!(fatima.len(), 1);
    assert!(fatima[0].is_guardian() && fatima[0].guardian_record);
    let hakim = find(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "Hakim").await;
    assert_eq!(hakim.len(), 1);
    assert!(hakim[0].memberships.is_empty(), "no account");
    assert!(hakim[0].is_guardian(), "a guardian record is enough: their email is contact data too");
    // The director is not a guardian, whatever else they are.
    let director = {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        db::persons::get_person(&req.tx, ids::PERSON_SIDR_DIRECTOR).await.unwrap().expect("the director's person")
    };
    assert!(!director.is_guardian());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_search_does_not_match_a_guardians_email_without_contact_visibility() {
    let Some(db) = TestDb::start().await else { return };
    db.owner.execute("UPDATE persons SET email = 'hakim.belaid@example.test' WHERE name_ar = 'حكيم بلعيد'", &[]).await.unwrap();
    // The director (grant by default) and the desk administrator find a guardian by email; Yusuf does not.
    for (who, membership, finds) in [
        ("director", ids::MEMBERSHIP_SIDR_DIRECTOR, true),
        ("desk administrator", sids::MEMBERSHIP_SIDR_DESK, true),
        ("administrator without the grant", ids::MEMBERSHIP_SIDR_YUSUF, false),
    ] {
        for q in ["hakim.belaid@example.test", "fatima.benali@example"] {
            let all = {
                let mut conn = db.app().await;
                let req = db.act_as(&mut conn, membership).await;
                list_people(&req.tx, &PeopleQuery { q: Some(q.to_string()), role: None, status: None, audience: Audience::All, insured: None, limit: 50, offset: 0, filter: None }).await.unwrap()
            };
            assert_eq!(!all.is_empty(), finds, "{who} searching `{q}`");
        }

    }
    // A staff member's email is not contact data: everyone who may open the list can search it. (Amina is
    // also a guardian, so hers is hidden from Yusuf: the rule is about the person, not the context.)
    let by_staff_email = {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
        list_people(&req.tx, &PeopleQuery { q: Some("director@sidr".into()), role: None, status: None, audience: Audience::All, insured: None, limit: 50, offset: 0, filter: None }).await.unwrap()
    };
    assert_eq!(by_staff_email.len(), 1, "the director's email (not a guardian's) still matches");
    // Names always match, with or without the grant.
    assert_eq!(find(&db, ids::MEMBERSHIP_SIDR_YUSUF, "حكيم").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn people_013_facets_are_unpaged_distinct_and_do_not_infer_hidden_email() {
    use db::persons::{PeopleFilter, list_people_with_facets};
    let Some(db) = TestDb::start().await else { return };
    db.owner.execute("UPDATE persons SET email=NULL WHERE name_ar='حكيم بلعيد'", &[]).await.unwrap();
    let mut conn = db.app().await;
    for (membership, visible) in [(ids::MEMBERSHIP_SIDR_DIRECTOR, true), (ids::MEMBERSHIP_SIDR_YUSUF, false)] {
        let req = db.act_as(&mut conn, membership).await;
        let query = PeopleQuery { q: Some("حكيم".into()), audience: Audience::Guardians, limit: 1, ..PeopleQuery::default() };
        let (rows, facets) = list_people_with_facets(&req.tx, &query).await.unwrap();
        assert_eq!(facets.all, 1);
        assert_eq!(facets.without_email, i64::from(visible));
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].memberships.iter().any(|m| m.has_account));
        let (missing, same) = list_people_with_facets(&req.tx, &PeopleQuery { filter: Some(PeopleFilter::WithoutEmail), ..query.clone() }).await.unwrap();
        assert_eq!(missing.len(), usize::from(visible));
        assert_eq!(same.all, facets.all, "filter does not change the facet population");
        let (empty_page, same) = list_people_with_facets(&req.tx, &PeopleQuery { offset: 1000, ..query }).await.unwrap();
        assert!(empty_page.is_empty());
        assert_eq!(same.all, facets.all, "empty sentinel retains counts");
    }
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (rows, facets) = list_people_with_facets(&req.tx, &PeopleQuery { q: Some("Amina".into()), limit: 30, ..PeopleQuery::default() }).await.unwrap();
    assert_eq!((rows.len(), facets.all, facets.linked), (1, 1, 1));
    assert!(rows[0].memberships.len() >= 2, "teacher and guardian listed once");
}
