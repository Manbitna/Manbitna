//! `db::numbers` (feature 002 T019): a number is added, changed and corrected as history, never
//! edited in place; read only through `app.reveal_contact_number`; audited without the digits.

use access_tests::family::date;
use access_tests::{TestDb, new_id};
use db::audit::actions;
use db::numbers::{NumberChange, NumberOutcome, change_number, reveal_number};
use seed::ids;
use uuid::Uuid;

async fn new_person(db: &TestDb) -> Uuid {
    let id = new_id();
    db::persons::insert_person(
        &db.owner,
        ids::SIDR,
        &db::persons::NewPerson { id, name_ar: Some("وليّ أمر"), name_latin: None, email: None },
    )
    .await
    .unwrap();
    id
}

async fn change(
    db: &TestDb,
    membership: Uuid,
    person: Uuid,
    number: &str,
    today: chrono::NaiveDate,
    reason: Option<&str>,
) -> Result<NumberOutcome, db::Error> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    let id = new_id();
    let outcome = change_number(
        &request.tx,
        &request.actor,
        request.request_id,
        &NumberChange { id, person_id: person, number_e164: number, today, reason },
    )
    .await?;
    request.commit().await.unwrap();
    Ok(outcome)
}

/// (number, starts_on, ends_on, ended_reason, verified) of every row of a person, oldest first.
async fn history(db: &TestDb, person: Uuid) -> Vec<(String, chrono::NaiveDate, Option<chrono::NaiveDate>, Option<String>, bool)> {
    db.owner
        .query(
            "SELECT number_e164, starts_on, ends_on, ended_reason, verified_at IS NOT NULL \
               FROM contact_numbers WHERE person_id = $1 ORDER BY starts_on, ends_on NULLS LAST, created_at, id",
            &[&person],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adding_then_changing_a_number_keeps_the_history() {
    let Some(db) = TestDb::start().await else { return };
    let p = new_person(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;

    let first = change(&db, director, p, "+213555112233", date(2026, 9, 1), None).await.unwrap();
    assert!(matches!(first, NumberOutcome::Added { .. }));
    // The same number again is a no-op, with no reason needed.
    let again = change(&db, director, p, "+213555112233", date(2026, 9, 2), None).await.unwrap();
    assert!(matches!(again, NumberOutcome::Unchanged { .. }));

    let second = change(&db, director, p, "+213555998877", date(2026, 11, 30), Some("رقم جديد")).await.unwrap();
    let NumberOutcome::Changed { id, previous_id } = second else { panic!("{second:?}") };
    assert_ne!(id, previous_id);

    let rows = history(&db, p).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], ("+213555112233".into(), date(2026, 9, 1), Some(date(2026, 11, 30)), Some("رقم جديد".into()), false));
    // The new number starts today, open, and is unverified: verification is a desk action.
    assert_eq!(rows[1], ("+213555998877".into(), date(2026, 11, 30), None, None, false));

    // Reading goes through app.reveal_contact_number, for the day asked.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, director).await;
    assert_eq!(reveal_number(&request.tx, p, date(2026, 11, 29)).await.unwrap().unwrap().number_e164, "+213555112233");
    let now = reveal_number(&request.tx, p, date(2026, 11, 30)).await.unwrap().unwrap();
    assert_eq!(now.number_e164, "+213555998877");
    assert_eq!(now.contact_number_id, id);
    assert!(now.verified_at.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_number_corrected_the_day_it_was_entered_leaves_an_empty_period() {
    let Some(db) = TestDb::start().await else { return };
    let p = new_person(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let today = date(2026, 11, 30);
    change(&db, director, p, "+213555000001", today, None).await.unwrap();
    change(&db, director, p, "+213555000002", today, Some("خطأ في الإدخال")).await.unwrap();
    change(&db, director, p, "+213555000003", today, Some("خطأ في الإدخال")).await.unwrap();

    let rows = history(&db, p).await;
    assert_eq!(rows.len(), 3);
    // The first two are closed on their own day: empty periods, kept with their reason.
    for (i, number) in ["+213555000001", "+213555000002"].into_iter().enumerate() {
        assert_eq!(rows[i].0, number);
        assert_eq!((rows[i].1, rows[i].2), (today, Some(today)), "row {i} is an empty period");
        assert_eq!(rows[i].3.as_deref(), Some("خطأ في الإدخال"));
    }
    assert_eq!(rows[2], ("+213555000003".into(), today, None, None, false));

    // Only the open row is current, today and afterwards; the empty ones never were.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, director).await;
    for on in [today, date(2026, 12, 1)] {
        let revealed = reveal_number(&request.tx, p, on).await.unwrap().unwrap();
        assert_eq!(revealed.number_e164, "+213555000003", "on {on}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_needs_a_reason_and_an_e164_number_and_writes_nothing_otherwise() {
    let Some(db) = TestDb::start().await else { return };
    let p = new_person(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let today = date(2026, 11, 30);
    change(&db, director, p, "+213555112233", date(2026, 9, 1), None).await.unwrap();

    for reason in [None, Some(""), Some("   ")] {
        let err = change(&db, director, p, "+213555998877", today, reason).await.expect_err("a change without a reason");
        assert!(matches!(err, db::Error::Data(_)), "{err}");
    }
    for bad in ["0555998877", "213555998877", "+0555998877", "+1234", "+213 555 99 88 77", ""] {
        let err = change(&db, director, p, bad, today, Some("رقم جديد")).await.expect_err(bad);
        assert!(matches!(err, db::Error::Data(_)), "`{bad}`: {err}");
    }
    // Nothing was written by any of them.
    let rows = history(&db, p).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].2, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_holder_of_contact_visibility_reads_a_number_through_the_function() {
    let Some(db) = TestDb::start().await else { return };
    let p = new_person(&db).await;
    change(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, p, "+213555112233", date(2026, 9, 1), None).await.unwrap();
    let on = date(2026, 11, 30);

    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(reveal_number(&request.tx, p, on).await.unwrap().is_some());
    drop(request);
    // The default administrator has no such grant: the function returns nothing.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(reveal_number(&request.tx, p, on).await.unwrap().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audit_trail_names_actor_and_reason_and_never_holds_a_number() {
    let Some(db) = TestDb::start().await else { return };
    let p = new_person(&db).await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    change(&db, director, p, "+213555112233", date(2026, 9, 1), None).await.unwrap();
    change(&db, director, p, "+213555998877", date(2026, 11, 30), Some("رقم جديد")).await.unwrap();
    // A refused change writes no event.
    let _ = change(&db, director, p, "+213555998877", date(2026, 12, 1), Some("x")).await;

    let events = db
        .owner
        .query(
            "SELECT action, actor_membership_id, reason, changes::text FROM audit_events \
              WHERE entity_type = 'contact_number' ORDER BY occurred_at, action",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(events.len(), 2, "one event per real change; the repeat of the same number wrote none");
    let by_action = |a: &str| events.iter().find(|e| e.get::<_, String>(0) == a).unwrap_or_else(|| panic!("no {a}"));
    let added = by_action(actions::CONTACT_NUMBER_ADDED);
    let changed = by_action(actions::CONTACT_NUMBER_CHANGED);
    for e in [added, changed] {
        assert_eq!(e.get::<_, Option<Uuid>>(1), Some(director), "the actor");
    }
    assert_eq!(changed.get::<_, Option<String>>(2).as_deref(), Some("رقم جديد"));
    assert!(added.get::<_, String>(3).contains("…2233"));
    let change_text: String = changed.get(3);
    assert!(change_text.contains("…2233") && change_text.contains("…8877"), "{change_text}");
    for e in &events {
        let text: String = e.get(3);
        for clear in ["555112233", "555998877", "213555"] {
            assert!(!text.contains(clear), "the audit event holds `{clear}`: {text}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// User story 4 (T090; quickstart V15): the shared-phone check, the desk verification and the rules
// about who may stamp what.

use db::audit::actions as audit_actions;
use db::guardians::{DeskCheck, phone_matches};
use domain::students::VerificationDocument;
use domain::{Action, Actor, Decision, Member, Permission, Resource, Role, can};

async fn desk_check(db: &TestDb, membership: Uuid, check: &DeskCheck<'_>) -> Option<db::guardians::Verified> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, membership).await;
    let done = db::guardians::verify(&request.tx, &request.actor, request.request_id, check).await.unwrap();
    request.commit().await.unwrap();
    done
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_desk_check_stamps_identity_number_and_the_chosen_links_with_one_event() {
    let Some(db) = TestDb::start().await else { return };
    let today = date(2026, 11, 30);
    let fatima = seed::students::ids::GUARDIAN_FATIMA;
    let amine = seed::students::ids::STUDENT_AMINE;
    let leila = seed::students::ids::STUDENT_LEILA;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;

    // Nothing is verified in the fixtures. The desk sees the family booklet and ticks identity, the
    // number and the link to أمين only.
    let done = desk_check(
        &db,
        director,
        &DeskCheck { guardian_id: fatima, document: VerificationDocument::FamilyBooklet, student_ids: Some(&[amine]), verify_number: true, today },
    )
    .await
    .expect("the guardian exists");
    assert_eq!((done.links, done.number), (1, true));

    // Who, when and the kind of document, for the three things, and nothing for the link not ticked.
    let identity = db
        .owner
        .query_one("SELECT identity_verified_by, identity_verified_at IS NOT NULL, identity_verification_document::text FROM guardians WHERE id = $1", &[&fatima])
        .await
        .unwrap();
    assert_eq!((identity.get::<_, Option<Uuid>>(0), identity.get::<_, bool>(1), identity.get::<_, Option<String>>(2).as_deref()), (Some(director), true, Some("family_booklet")));
    let number = db
        .owner
        .query_one(
            "SELECT n.verified_by, n.verified_at IS NOT NULL, n.verification_document::text FROM contact_numbers n JOIN guardians g ON g.person_id = n.person_id \
              WHERE g.id = $1 AND n.ends_on IS NULL",
            &[&fatima],
        )
        .await
        .unwrap();
    assert_eq!((number.get::<_, Option<Uuid>>(0), number.get::<_, bool>(1), number.get::<_, Option<String>>(2).as_deref()), (Some(director), true, Some("family_booklet")));
    let stamped = |student: Uuid| {
        let owner = &db.owner;
        async move {
            owner
                .query_one("SELECT verified_by, verification_document::text FROM guardian_links WHERE guardian_id = $1 AND student_id = $2 AND ends_on IS NULL", &[&fatima, &student])
                .await
                .unwrap()
        }
    };
    let amine_link = stamped(amine).await;
    assert_eq!((amine_link.get::<_, Option<Uuid>>(0), amine_link.get::<_, Option<String>>(1).as_deref()), (Some(director), Some("family_booklet")));
    let leila_link = stamped(leila).await;
    assert_eq!(leila_link.get::<_, Option<Uuid>>(0), None, "the link that was not ticked is not stamped");

    // One audit event, with the kind of document and no number.
    let events = db
        .owner
        .query("SELECT actor_membership_id, changes::text FROM audit_events WHERE action = $1 AND entity_id = $2", &[&audit_actions::GUARDIAN_VERIFIED, &fatima])
        .await
        .unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].get::<_, Option<Uuid>>(0), Some(director));
    let text: String = events[0].get(1);
    assert!(text.contains("family_booklet") && !text.contains("555112233") && !text.contains("+213"), "{text}");

    // An unknown guardian is no guardian of this school.
    assert!(desk_check(&db, director, &DeskCheck { guardian_id: Uuid::from_u128(5), document: VerificationDocument::IdCard, student_ids: None, verify_number: true, today }).await.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_administrator_without_contact_visibility_stamps_identity_and_links_but_not_the_number() {
    let Some(db) = TestDb::start().await else { return };
    let today = date(2026, 11, 30);
    let fatima = seed::students::ids::GUARDIAN_FATIMA;
    // The default administrator holds no `contact_visibility`: the policy lets her verify identity,
    // relationship and payer role, and refuses the number (the pages and the API answer 403).
    let yusuf = ids::MEMBERSHIP_SIDR_YUSUF;
    let member = |grants: &[Permission]| Actor::Member(Member { school_id: ids::SIDR, membership_id: yusuf, person_id: Uuid::from_u128(8), role: Role::Administrator, grants: grants.to_vec() });
    let school = Resource::School(ids::SIDR);
    assert_eq!(can(&member(&[]), Action::VerifyDeskIdentity, &school), Decision::Allow);
    assert!(matches!(can(&member(&[]), Action::ChangeContactNumber, &school), Decision::Deny(_)), "the number needs the grant");
    assert_eq!(can(&member(&[Permission::ContactVisibility]), Action::ChangeContactNumber, &school), Decision::Allow);

    // The app then asks for the stamp without the number: identity and links are stamped, the number is not.
    let done = desk_check(&db, yusuf, &DeskCheck { guardian_id: fatima, document: VerificationDocument::IdCard, student_ids: None, verify_number: false, today }).await.unwrap();
    assert_eq!((done.links, done.number), (2, false));
    let number_stamp: bool = db
        .owner
        .query_one(
            "SELECT n.verified_at IS NOT NULL FROM contact_numbers n JOIN guardians g ON g.person_id = n.person_id WHERE g.id = $1 AND n.ends_on IS NULL",
            &[&fatima],
        )
        .await
        .unwrap()
        .get(0);
    assert!(!number_stamp, "a number stays unverified until someone with contact_visibility stamps it");
    let identity: bool = db.owner.query_one("SELECT identity_verified_at IS NOT NULL FROM guardians WHERE id = $1", &[&fatima]).await.unwrap().get(0);
    assert!(identity);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_number_is_found_before_it_is_confirmed_and_never_by_the_guardian_it_belongs_to() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // The two unrelated guardians of the fixtures share one family number.
    let shared = seed::students::SHARED_FAMILY_NUMBER_E164;
    let all = phone_matches(&request.tx, shared, None, request.actor.school.today).await.unwrap();
    assert_eq!(all.len(), 2);
    // Entering it for one of them finds only the other (the guardian is not their own conflict).
    let holder = all[0].person_id;
    let others = phone_matches(&request.tx, shared, Some(holder), request.actor.school.today).await.unwrap();
    assert_eq!(others.len(), 1);
    assert_ne!(others[0].person_id, holder);
    // A number nobody has is free.
    assert!(phone_matches(&request.tx, "+213555999000", None, request.actor.school.today).await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_column_holds_a_document_number() {
    let Some(db) = TestDb::start().await else { return };
    // The desk records the kind of document (an enum of two values), never its number: no column of the
    // three tables that carry a verification stamp is anything but the stamp itself.
    let rows = db
        .owner
        .query(
            "SELECT table_name, column_name, udt_name FROM information_schema.columns \
              WHERE table_schema = 'public' AND table_name IN ('guardians', 'guardian_links', 'contact_numbers') \
                AND (column_name ILIKE '%document%' OR column_name ILIKE '%id_number%' OR column_name ILIKE '%card%' OR column_name ILIKE '%booklet%')",
            &[],
        )
        .await
        .unwrap();
    assert!(!rows.is_empty());
    for r in &rows {
        let (table, column, udt): (String, String, String) = (r.get(0), r.get(1), r.get(2));
        assert!(column.ends_with("verification_document") && udt == "verification_document", "{table}.{column} ({udt}) must be the document kind enum");
    }
}
