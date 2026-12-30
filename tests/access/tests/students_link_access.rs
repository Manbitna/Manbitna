//! Access follows the links, on the very next request (feature 002 T089; quickstart V13; US4-1,
//! US4-2; constitution III; research R2 "half-open").
//!
//! The links are changed through `db::links` as the Sidr director, and the facts are asked of the real
//! `RelationshipProvider` of 002 in a request of the guardian's own membership: a link ended today
//! removes the child from the guardian's chooser and profile at once, a link starting tomorrow gives
//! nothing today, earlier charges stay with the earlier payer, and the history says who, when and why.

use access_tests::reach::today as db_today;
use access_tests::{TestDb, new_id};
use chrono::{Days, NaiveDate};
use db::links::{ChangeLink, EndLink, LinkEdit};
use db::relationships::{Family, guardian_children, payers_of};
use db::students::HistoryScope;
use domain::RelationshipProvider;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn plus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_add_days(Days::new(days)).unwrap()
}

async fn end_link(db: &TestDb, student: Uuid, guardian: Uuid, on: NaiveDate, reason: &str, today: NaiveDate) {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::links::end_at(
        &request.tx,
        &request.actor,
        request.request_id,
        &EndLink { student_id: student, guardian_id: guardian, ends_on: on, reason, leave_without_guardian: true, payer: db::links::PayerChoice::Nobody, today },
        &mut new_id,
    )
    .await
    .unwrap();
    request.commit().await.unwrap();
}

async fn change_link(db: &TestDb, student: Uuid, guardian: Uuid, on: NaiveDate, reason: &str, edit: LinkEdit, today: NaiveDate) {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    db::links::change_from(
        &request.tx,
        &request.actor,
        request.request_id,
        &ChangeLink { student_id: student, guardian_id: guardian, effective_on: on, reason, edit, payer: db::links::PayerChoice::Nobody, today },
        &mut next,
    )
    .await
    .unwrap();
    request.commit().await.unwrap();
}

/// What a guardian's own request sees on `on`: the chooser, the profile check and the family
/// function the policy tests use.
async fn as_guardian(db: &TestDb, membership: Uuid, person: Uuid, student: Uuid, on: NaiveDate) -> (Vec<Uuid>, bool, Vec<Uuid>) {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let chooser = guardian_children(&req.tx, person, on).await.unwrap().iter().map(|c| c.student_id).collect();
    let profile = Family::new(&req.tx).guardian_can_view_child(person, student, on).await;
    let ids: Vec<Uuid> = req
        .tx
        .query("SELECT app.guardian_student_ids($1, $2)", &[&person, &on])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    (chooser, profile, ids)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_ended_today_removes_the_child_on_the_very_next_request() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amina = (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::PERSON_SIDR_AMINA);
    let (chooser, profile, by_function) = as_guardian(&db, amina.0, amina.1, sids::STUDENT_SALMA, today).await;
    assert_eq!(chooser, [sids::STUDENT_SALMA]);
    assert!(profile);
    assert_eq!(by_function, [sids::STUDENT_SALMA]);

    // V13: the office ends Amina's link to سلمى today, with a reason.
    end_link(&db, sids::STUDENT_SALMA, sids::GUARDIAN_AMINA, today, "انتهاء الوصاية", today).await;

    let (chooser, profile, by_function) = as_guardian(&db, amina.0, amina.1, sids::STUDENT_SALMA, today).await;
    assert!(chooser.is_empty(), "gone from the chooser on the very next request");
    assert!(!profile, "and from the profile");
    assert!(by_function.is_empty(), "and from the database function every reader uses");
    // The half-open boundary: yesterday the link still held.
    let (chooser, profile, _) = as_guardian(&db, amina.0, amina.1, sids::STUDENT_SALMA, today.pred_opt().unwrap()).await;
    assert_eq!((chooser, profile), (vec![sids::STUDENT_SALMA], true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_ending_tomorrow_holds_today_and_a_link_starting_tomorrow_gives_nothing_today() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let tomorrow = plus(today, 1);
    let fatima = (sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA);

    // Ending from tomorrow keeps today's access and removes tomorrow's.
    end_link(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, tomorrow, "انتهاء غدًا", today).await;
    assert!(as_guardian(&db, fatima.0, fatima.1, sids::STUDENT_AMINE, today).await.1);
    assert!(!as_guardian(&db, fatima.0, fatima.1, sids::STUDENT_AMINE, tomorrow).await.1);

    // A link that starts tomorrow (a new guardian of ليلى) gives nothing today and holds tomorrow.
    let newcomer_person = new_id();
    let newcomer = new_id();
    db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id: newcomer_person, name_ar: Some("وليّ يبدأ غدًا"), name_latin: None, email: None }).await.unwrap();
    db.owner
        .execute("INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)", &[&newcomer, &ids::SIDR, &newcomer_person, &DIRECTOR])
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, 'uncle', 2, $4, 'enrolment', $5)",
            &[&ids::SIDR, &newcomer, &sids::STUDENT_LEILA, &tomorrow, &DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    let family = Family::new(&req.tx);
    assert!(!family.guardian_can_view_child(newcomer_person, sids::STUDENT_LEILA, today).await, "starts tomorrow: nothing today");
    assert!(family.guardian_can_view_child(newcomer_person, sids::STUDENT_LEILA, tomorrow).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn earlier_charges_stay_with_the_earlier_payer_and_the_scheduled_payer_sees_nothing_before_the_date() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let from = plus(today, 30);
    // V14: the payer of أمين changes from كريم to فاطمة from a date next month.
    change_link(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, from, "تغيير الدافع", LinkEdit { is_payer: Some(false), ..LinkEdit::default() }, today).await;
    change_link(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, from, "تغيير الدافع", LinkEdit { is_payer: Some(true), ..LinkEdit::default() }, today).await;

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    let family = Family::new(&req.tx);
    // A charge dated before the change belongs to كريم; one dated from it, to فاطمة.
    assert_eq!(payers_of(&req.tx, sids::STUDENT_AMINE, plus(from, 0).pred_opt().unwrap()).await.unwrap(), [sids::PERSON_KARIM]);
    assert_eq!(payers_of(&req.tx, sids::STUDENT_AMINE, from).await.unwrap(), [sids::PERSON_FATIMA]);
    // The family policy follows the same dates: فاطمة sees أمين's charges only from the date, كريم until it.
    assert!(!family.guardian_can_see_charges(sids::PERSON_FATIMA, sids::STUDENT_AMINE, today).await, "not a payer today");
    assert!(family.guardian_can_see_charges(sids::PERSON_FATIMA, sids::STUDENT_AMINE, from).await);
    assert!(family.guardian_can_see_charges(sids::PERSON_KARIM, sids::STUDENT_AMINE, today).await);
    assert!(!family.guardian_can_see_charges(sids::PERSON_KARIM, sids::STUDENT_AMINE, from).await, "no longer the payer, and can_see_charges is off");
    // He is still linked, with attendance off as before: access to the child itself is a separate fact.
    assert!(family.guardian_can_view_child(sids::PERSON_KARIM, sids::STUDENT_AMINE, from).await);
    assert!(!family.guardian_receives_attendance(sids::PERSON_KARIM, sids::STUDENT_AMINE, today).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_history_shows_who_when_and_why() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    end_link(&db, sids::STUDENT_SALMA, sids::GUARDIAN_AMINA, today, "انتهاء الوصاية بقرار", today).await;
    change_link(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, plus(today, 5), "تعديل الدافع", LinkEdit { is_payer: Some(false), ..LinkEdit::default() }, today).await;

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    let page = db::students::history(&req.tx, sids::STUDENT_SALMA, HistoryScope::Office, None, 50).await.unwrap();
    let ended = page.items.iter().find(|e| e.action == "guardian_link.ended").expect("the end is in the history");
    assert_eq!(ended.reason.as_deref(), Some("انتهاء الوصاية بقرار"), "why");
    assert_eq!(ended.effective_on, Some(today), "from when it applies");
    assert!(ended.actor_name_ar.is_some() || ended.actor_name_latin.is_some(), "who");
    assert!(ended.occurred_at > chrono::DateTime::<chrono::Utc>::from_timestamp(0, 0).unwrap(), "when it was recorded");
    let changed = db::students::history(&req.tx, sids::STUDENT_AMINE, HistoryScope::Office, None, 50).await.unwrap();
    let event = changed.items.iter().find(|e| e.action == "guardian_link.changed").expect("the change is in the history");
    assert_eq!(event.reason.as_deref(), Some("تعديل الدافع"));
    assert_eq!(event.effective_on, Some(plus(today, 5)));
    assert_eq!(event.details["is_payer"], serde_json::json!(false), "the office sees the flags of the new period");
}

/// FR-026, constitution III: a merge takes access from the duplicate at once, and the kept guardian sees
/// what both saw together, no child and no charge more. Nothing crosses a school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_merge_never_widens_what_a_person_sees_and_never_crosses_schools() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let amina = (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::PERSON_SIDR_AMINA);
    let fatima = (sids::MEMBERSHIP_SIDR_FATIMA, sids::PERSON_FATIMA);
    let theirs: Uuid = db.owner.query_one("SELECT id FROM guardians WHERE school_id = $1 ORDER BY id LIMIT 1", &[&ids::NOUR]).await.unwrap().get(0);
    let mut conn = db.app().await;
    let merge = |duplicate_id, keep_id, verified: bool| db::links::Merge {
        duplicate_id,
        keep_id,
        reason: "نفس الشخص",
        unite_flags: Some(false),
        verification: verified.then_some(db::guardians::DeskVerification { document: domain::students::VerificationDocument::IdCard }),
        today,
    };
    // Another school's guardian is neither a duplicate nor a record to keep.
    let request = db.act_as(&mut conn, DIRECTOR).await;
    assert!(matches!(db::links::merge(&request, &merge(sids::GUARDIAN_AMINA, theirs, false)).await, Err(db::links::MergeError::KeepInvalid)));
    assert!(matches!(db::links::merge(&request, &merge(theirs, sids::GUARDIAN_AMINA, false)).await, Err(db::links::MergeError::NotFound)));
    let crossing = request.tx.execute("UPDATE guardians SET merged_into = $2 WHERE id = $1", &[&sids::GUARDIAN_AMINA, &theirs]).await;
    assert!(crossing.is_err(), "the foreign key keeps a merge inside one school");
    drop(request);

    let sees_charges = |membership, person| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let req = db.act_as(&mut conn, membership).await;
            Family::new(&req.tx).guardian_can_see_charges(person, sids::STUDENT_SALMA, today).await
        }
    };
    let hers = as_guardian(&db, fatima.0, fatima.1, sids::STUDENT_SALMA, today).await;
    assert!(!hers.1);
    let copy = as_guardian(&db, amina.0, amina.1, sids::STUDENT_SALMA, today).await;
    let copy_charges = sees_charges(amina.0, amina.1).await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::links::merge(&request, &merge(sids::GUARDIAN_AMINA, sids::GUARDIAN_FATIMA, false)).await.unwrap();
    request.commit().await.unwrap();
    let (chooser, profile, by_function) = as_guardian(&db, amina.0, amina.1, sids::STUDENT_SALMA, today).await;
    assert!(chooser.is_empty() && !profile && by_function.is_empty(), "the duplicate's account loses the child on the next request");
    // The kept guardian sees both sets of children and nothing else, and charges only as the copy did.
    let mut both: Vec<Uuid> = hers.0.iter().chain(&copy.0).copied().collect();
    let mut now = as_guardian(&db, fatima.0, fatima.1, sids::STUDENT_SALMA, today).await.0;
    both.sort();
    now.sort();
    assert_eq!(now, both);
    assert_eq!(sees_charges(fatima.0, fatima.1).await, copy_charges);
    assert!(!sees_charges(amina.0, amina.1).await);
    // The new link is unverified: notices and messages wait for the desk (002 FR-008).
    let link = |g: Uuid| {
        let owner = &db.owner;
        async move { owner.query_one("SELECT verified_at IS NOT NULL FROM guardian_links WHERE guardian_id = $1 AND student_id = $2 AND ends_on IS NULL", &[&g, &sids::STUDENT_SALMA]).await.unwrap().get::<_, bool>(0) }
    };
    assert!(!link(sids::GUARDIAN_FATIMA).await);
}

/// 002 FR-030, constitution III: a linked but unverified guardian is named to the office and is never a
/// recipient; the desk check is what makes them one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unverified_guardian_is_named_and_is_no_recipient_of_a_presence_request() {
    let Some(db) = TestDb::start().await else { return };
    db.owner.execute("UPDATE guardian_links SET verified_at = NULL, verified_by = NULL, verification_document = NULL WHERE student_id = $1", &[&sids::STUDENT_AMINE]).await.unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let ids_of = |r: &db::presence::Recipients| (r.guardians.iter().map(|g| g.guardian_id).collect::<Vec<_>>(), r.unverified.iter().map(|g| g.0).collect::<Vec<_>>());
    let before = db::presence::recipients(&request, sids::STUDENT_AMINE).await.unwrap();
    assert_eq!(ids_of(&before), (vec![], vec![sids::GUARDIAN_FATIMA, sids::GUARDIAN_KARIM]));
    let check = db::guardians::DeskCheck {
        guardian_id: sids::GUARDIAN_FATIMA,
        document: domain::students::VerificationDocument::FamilyBooklet,
        student_ids: None,
        verify_number: false,
        today: request.actor.school.today,
    };
    db::guardians::verify(&request.tx, &request.actor, request.request_id, &check).await.unwrap();
    let after = db::presence::recipients(&request, sids::STUDENT_AMINE).await.unwrap();
    assert_eq!(ids_of(&after), (vec![sids::GUARDIAN_FATIMA], vec![sids::GUARDIAN_KARIM]));
}
