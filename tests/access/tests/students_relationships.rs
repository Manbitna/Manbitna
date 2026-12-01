//! The family side of the relationships (feature 002 T018; research R6; constitution III):
//! `db::relationships::Family` (the guardian and student methods of `RelationshipProvider`) and the
//! queries `guardian_children`, `guardians_of` and `payers_of`. Each answers from the school-local
//! date it is given, with the half-open predicate, and a shared surname, address or phone grants
//! nothing.

use access_tests::family::{FamilyRows, date, period_start, seed_family};
use access_tests::{TestDb, new_id};
use chrono::NaiveDate;
use db::relationships::{Family, guardian_children, guardians_of, payers_of};
use domain::RelationshipProvider;
use seed::ids;
use uuid::Uuid;

const NUMBER: &str = "+213555112233";

async fn fixture() -> Option<(TestDb, FamilyRows)> {
    let db = TestDb::start().await?;
    let f = seed_family(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, NUMBER, "1001").await;
    Some((db, f))
}

/// An extra guardian person (with a number and an email) and their guardian row.
async fn add_guardian(db: &TestDb, f: &FamilyRows, name: &str, email: &str, number: &str) -> (Uuid, Uuid) {
    let (person, guardian) = (new_id(), new_id());
    db::persons::insert_person(
        &db.owner,
        f.school,
        &db::persons::NewPerson { id: person, name_ar: Some(name), name_latin: None, email: Some(email) },
    )
    .await
    .unwrap();
    db.owner
        .execute(
            "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
            &[&guardian, &f.school, &person, &f.created_by],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
            &[&new_id(), &f.school, &person, &number, &period_start(), &f.created_by],
        )
        .await
        .unwrap();
    (person, guardian)
}

#[allow(clippy::too_many_arguments)]
async fn add_link(
    db: &TestDb,
    f: &FamilyRows,
    guardian: Uuid,
    student: Uuid,
    relationship: &str,
    priority: i16,
    payer: bool,
    starts: NaiveDate,
    ends: Option<NaiveDate>,
) {
    let reason = ends.map(|_| "تغيير");
    db.owner
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, is_payer, starts_on, ends_on, ended_reason, reason, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, 'تسجيل', $11)",
            &[&new_id(), &f.school, &guardian, &student, &relationship, &priority, &payer, &starts, &ends, &reason, &f.created_by],
        )
        .await
        .unwrap();
}

/// Runs `check` on a `Family` over a request of `membership`.
macro_rules! as_family {
    ($db:ident, $membership:expr, $fam:ident, $request:ident, $body:block) => {{
        let mut conn = $db.app().await;
        let $request = $db.act_as(&mut conn, $membership).await;
        let $fam = Family::new(&$request.tx);
        $body
    }};
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_sees_a_child_exactly_while_the_link_is_current() {
    let Some((db, f)) = fixture().await else { return };
    // [2026-09-01, 2026-12-01)
    db.owner
        .execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'انتهاء' WHERE id = $1", &[&f.link, &date(2026, 12, 1)])
        .await
        .unwrap();
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
        for (on, want) in [
            (date(2026, 8, 31), false),
            (date(2026, 9, 1), true),
            (date(2026, 11, 30), true),
            (date(2026, 12, 1), false),
        ] {
            assert_eq!(family.guardian_can_view_child(f.guardian_person, f.student, on).await, want, "on {on}");
        }
        // Linked to this child is not linked to the other one, even though the siblings share a mother
        // in the data: the other student has no link of this guardian.
        assert!(!family.guardian_can_view_child(f.guardian_person, f.other_student, date(2026, 11, 30)).await);
        // A person who is no guardian at all, and a student's person, are not guardians of anyone.
        assert!(!family.guardian_can_view_child(f.student_person, f.student, date(2026, 11, 30)).await);
        assert!(!family.guardian_can_view_child(Uuid::from_u128(1), f.student, date(2026, 11, 30)).await);
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn charges_follow_the_payer_or_the_explicit_flag_and_attendance_its_flag() {
    let Some((db, f)) = fixture().await else { return };
    let on = date(2026, 11, 30);
    let probe = |payer: bool, charges: bool, attendance: bool| {
        let (db, link) = (&db, f.link);
        async move {
            db.owner
                .execute(
                    "UPDATE guardian_links SET is_payer = $2, can_see_charges = $3, receives_attendance = $4 WHERE id = $1",
                    &[&link, &payer, &charges, &attendance],
                )
                .await
                .unwrap();
        }
    };
    // Payer: sees charges. Not payer, flag off: does not. Not payer, flag on: does.
    for (payer, charges, attendance, sees, receives) in [
        (true, false, true, true, true),
        (false, false, true, false, true),
        (false, true, false, true, false),
        (false, false, false, false, false),
    ] {
        probe(payer, charges, attendance).await;
        as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
            assert_eq!(family.guardian_can_see_charges(f.guardian_person, f.student, on).await, sees, "payer {payer}, can_see_charges {charges}");
            assert_eq!(family.guardian_receives_attendance(f.guardian_person, f.student, on).await, receives, "receives_attendance {attendance}");
            // Seeing the child does not depend on any flag.
            assert!(family.guardian_can_view_child(f.guardian_person, f.student, on).await);
            drop(request);
        });
    }
    // Without a link, none of them holds.
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
        assert!(!family.guardian_can_see_charges(f.guardian_person, f.other_student, on).await);
        assert!(!family.guardian_receives_attendance(f.guardian_person, f.other_student, on).await);
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_owns_exactly_their_own_record() {
    let Some((db, f)) = fixture().await else { return };
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
        assert!(family.student_owns_record(f.student_person, f.student).await);
        assert!(!family.student_owns_record(f.student_person, f.other_student).await);
        assert!(!family.student_owns_record(f.other_student_person, f.student).await);
        assert!(!family.student_owns_record(f.guardian_person, f.student).await, "a guardian does not own the child's record");
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_surname_or_phone_or_sibling_grants_nothing() {
    let Some((db, f)) = fixture().await else { return };
    let on = date(2026, 11, 30);
    // A second guardian: the same family name, the very same number, linked to the OTHER student only.
    let (father_person, father) = add_guardian(&db, &f, "كريم بن علي", "karim@example.test", NUMBER).await;
    add_link(&db, &f, father, f.other_student, "father", 1, true, period_start(), None).await;
    // And a relative with the same surname and number and no link at all.
    let (cousin_person, _) = add_guardian(&db, &f, "عمر بن علي", "omar@example.test", NUMBER).await;

    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
        // The father reaches his own child and not his sibling-by-the-mother, whom the mother links.
        assert!(family.guardian_can_view_child(father_person, f.other_student, on).await);
        assert!(!family.guardian_can_view_child(father_person, f.student, on).await);
        assert!(family.guardian_can_view_child(f.guardian_person, f.student, on).await);
        assert!(!family.guardian_can_view_child(f.guardian_person, f.other_student, on).await);
        assert!(!family.guardian_can_see_charges(father_person, f.student, on).await);
        // The cousin shares everything the data could share and still reaches nobody.
        for student in [f.student, f.other_student] {
            assert!(!family.guardian_can_view_child(cousin_person, student, on).await);
            assert!(!family.guardian_can_see_charges(cousin_person, student, on).await);
            assert!(!family.guardian_receives_attendance(cousin_person, student, on).await);
        }
        let none = guardian_children(&request.tx, cousin_person, on).await.unwrap();
        assert!(none.is_empty());
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guardian_children_lists_current_links_with_status_relationship_and_payer() {
    let Some((db, f)) = fixture().await else { return };
    let today = date(2026, 11, 30);
    // A second child of the same mother, then archived: still listed, shown as withdrawn.
    add_link(&db, &f, f.guardian, f.other_student, "mother", 1, false, period_start(), None).await;
    db.owner
        .execute("UPDATE students SET status = 'withdrawn', status_since = $2 WHERE id = $1", &[&f.other_student, &date(2026, 11, 1)])
        .await
        .unwrap();
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, _family, request, {
        let children = guardian_children(&request.tx, f.guardian_person, today).await.unwrap();
        assert_eq!(children.len(), 2);
        let first = children.iter().find(|c| c.student_id == f.student).unwrap();
        assert_eq!((first.status.as_str(), first.relationship.as_str(), first.is_payer), ("enrolled", "mother", true));
        assert_eq!(first.name_ar.as_deref(), Some("أمين بن علي"));
        let second = children.iter().find(|c| c.student_id == f.other_student).unwrap();
        assert_eq!((second.status.as_str(), second.is_payer), ("withdrawn", false));
        drop(request);
    });

    // The link to the first child ends today: "ended today" removes it today, not tomorrow.
    db.owner
        .execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'انتهاء الوصاية' WHERE id = $1", &[&f.link, &today])
        .await
        .unwrap();
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, family, request, {
        let on_today: Vec<Uuid> = guardian_children(&request.tx, f.guardian_person, today).await.unwrap().iter().map(|c| c.student_id).collect();
        assert_eq!(on_today, vec![f.other_student]);
        let yesterday: Vec<Uuid> = guardian_children(&request.tx, f.guardian_person, date(2026, 11, 29)).await.unwrap().iter().map(|c| c.student_id).collect();
        assert!(yesterday.contains(&f.student));
        assert!(!family.guardian_can_view_child(f.guardian_person, f.student, today).await);
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guardians_of_orders_by_priority_and_shows_contact_only_with_the_grant() {
    let Some((db, f)) = fixture().await else { return };
    let on = date(2026, 11, 30);
    let (father_person, father) = add_guardian(&db, &f, "كريم بن علي", "karim@example.test", "+213555000999").await;
    add_link(&db, &f, father, f.student, "father", 2, false, period_start(), None).await;
    // A former guardian whose link ended last month, and a link that starts next year: neither is listed.
    let (_, former) = add_guardian(&db, &f, "جدة", "old@example.test", "+213555000888").await;
    add_link(&db, &f, former, f.student, "grandmother", 3, false, date(2026, 1, 1), Some(date(2026, 10, 30))).await;
    let (_, future) = add_guardian(&db, &f, "عمة", "aunt@example.test", "+213555000777").await;
    add_link(&db, &f, future, f.student, "aunt", 4, false, date(2027, 1, 1), None).await;

    // The director holds contact_visibility by default.
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, _family, request, {
        let views = guardians_of(&request.tx, f.student, on).await.unwrap();
        let order: Vec<(Uuid, i16)> = views.iter().map(|v| (v.person_id, v.priority)).collect();
        assert_eq!(order, vec![(f.guardian_person, 1), (father_person, 2)]);
        let mother = &views[0];
        assert_eq!((mother.relationship.as_str(), mother.is_payer, mother.receives_attendance, mother.can_see_charges), ("mother", true, true, false));
        let contact = mother.contact.as_ref().expect("the director sees the contact");
        assert_eq!(contact.number.as_ref().unwrap().number_e164, NUMBER);
        assert_eq!(contact.language, "ar");
        assert_eq!(views[1].contact.as_ref().unwrap().email.as_deref(), Some("karim@example.test"));
        drop(request);
    });
    // The default administrator, and a guardian, get the names and flags but no contact key at all.
    for membership in [ids::MEMBERSHIP_SIDR_YUSUF, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, ids::MEMBERSHIP_SIDR_AMINA_TEACHER] {
        as_family!(db, membership, _family, request, {
            let views = guardians_of(&request.tx, f.student, on).await.unwrap();
            assert_eq!(views.len(), 2, "{membership}");
            assert!(views.iter().all(|v| v.contact.is_none()), "{membership} must not receive any contact");
            drop(request);
        });
    }
    // Once the administrator holds the grant, the contact appears.
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, reason) VALUES ($1, $2, $3, 'contact_visibility', 'مكتب التسجيل')",
            &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF],
        )
        .await
        .unwrap();
    as_family!(db, ids::MEMBERSHIP_SIDR_YUSUF, _family, request, {
        let views = guardians_of(&request.tx, f.student, on).await.unwrap();
        assert!(views.iter().all(|v| v.contact.is_some()));
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn payers_of_answers_for_the_date_asked() {
    let Some((db, f)) = fixture().await else { return };
    // The timeline of the data model: the mother pays until 2027-09-01, the father from then on.
    let (father_person, father) = add_guardian(&db, &f, "كريم بن علي", "karim@example.test", "+213555000999").await;
    db.owner
        .execute("UPDATE guardian_links SET ends_on = $2, ended_reason = 'تغيير الدافع' WHERE id = $1", &[&f.link, &date(2027, 9, 1)])
        .await
        .unwrap();
    add_link(&db, &f, f.guardian, f.student, "mother", 1, false, date(2027, 9, 1), None).await;
    add_link(&db, &f, father, f.student, "father", 2, true, date(2027, 9, 1), None).await;
    as_family!(db, ids::MEMBERSHIP_SIDR_DIRECTOR, _family, request, {
        assert_eq!(payers_of(&request.tx, f.student, date(2026, 11, 30)).await.unwrap(), vec![f.guardian_person]);
        assert_eq!(payers_of(&request.tx, f.student, date(2027, 8, 31)).await.unwrap(), vec![f.guardian_person]);
        assert_eq!(payers_of(&request.tx, f.student, date(2027, 9, 1)).await.unwrap(), vec![father_person]);
        assert!(payers_of(&request.tx, f.student, date(2026, 8, 31)).await.unwrap().is_empty());
        assert!(payers_of(&request.tx, f.other_student, date(2026, 11, 30)).await.unwrap().is_empty());
        drop(request);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_schools_records_answer_nothing() {
    let Some((db, f)) = fixture().await else { return };
    let on = date(2026, 11, 30);
    // The Nour director asks about Sidr's student and guardian by id.
    as_family!(db, ids::MEMBERSHIP_NOUR_DIRECTOR, family, request, {
        assert!(!family.guardian_can_view_child(f.guardian_person, f.student, on).await);
        assert!(!family.student_owns_record(f.student_person, f.student).await);
        assert!(guardian_children(&request.tx, f.guardian_person, on).await.unwrap().is_empty());
        assert!(guardians_of(&request.tx, f.student, on).await.unwrap().is_empty());
        assert!(payers_of(&request.tx, f.student, on).await.unwrap().is_empty());
        drop(request);
    });
}
