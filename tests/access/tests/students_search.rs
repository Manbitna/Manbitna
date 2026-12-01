//! Student search (feature 002 T048; quickstart V6, V17; research R5; SC-003): Arabic with and
//! without vowel marks and letter variants, Latin spelling, school ID, linked guardians' names and
//! the last digits of their numbers, `matched_via`, the permission to search numbers, a teacher's
//! reach (003's real `app.student_ids_in_reach`), paging, the other school and archived students.
//!
//! The statements run as the application does: a `manbitna_app` connection and
//! `app.begin_request` for a fixture membership.

use access_tests::reach::{clear_fixture_reach, give_reach, today};
use access_tests::TestDb;
use db::search::{Attention, Cursor, MatchedVia, Page, Scope, StudentHit, StudentSearch, students};
use domain::students::StudentStatus;
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

/// Runs one search as `membership`, with the scope the application gives that role.
async fn search(db: &TestDb, membership: Uuid, q: &str, limit: i64, cursor: Option<&Cursor>, statuses: &[StudentStatus]) -> Page<StudentHit> {
    let on = today(&db.owner).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let scope = if req.actor.role == domain::Role::Teacher { Scope::Reach { membership_id: membership } } else { Scope::School };
    students(&req.tx, &StudentSearch { q, statuses, attention: None, cursor, limit, today: on, scope, through_guardians: true }).await.expect("search")
}

async fn first_page(db: &TestDb, membership: Uuid, q: &str) -> Vec<StudentHit> {
    search(db, membership, q, 25, None, &[]).await.items
}

fn ids_of(hits: &[StudentHit]) -> Vec<Uuid> {
    hits.iter().map(|h| h.student_id).collect()
}

/// The student of Sidr with this exact stored name.
async fn student_named(db: &TestDb, name: &str) -> Uuid {
    db.owner
        .query_one("SELECT s.id FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.school_id = $1 AND p.name_ar = $2", &[&ids::SIDR, &name])
        .await
        .unwrap_or_else(|e| panic!("no student named {name}: {e}"))
        .get(0)
}

/// The vowel marks and tatweel removed.
fn without_marks(name: &str) -> String {
    name.chars().filter(|c| !matches!(*c, '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}')).collect()
}

/// The letter variants flattened the other way: a bare alef for أ/إ/آ, ه for ة, ي for ى.
fn flattened(name: &str) -> String {
    without_marks(name)
        .chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            other => other,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_twenty_name_sample_is_found_without_vowel_marks_and_across_letter_variants_on_the_first_page() {
    let Some(db) = TestDb::start().await else { return };
    for (name, _, _, _) in seed::students::SAMPLE {
        let id = student_named(&db, name).await;
        for query in [without_marks(name), flattened(name), name.to_string()] {
            let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, &query).await;
            assert!(ids_of(&hits).contains(&id), "`{query}` (for `{name}`) is not on the first page: {} hits", hits.len());
            let hit = hits.iter().find(|h| h.student_id == id).unwrap();
            assert_eq!(hit.name_ar.as_deref(), Some(name), "the stored spelling is returned exactly as entered");
        }
    }
    // The two the quickstart names: `إيمان` found with `ايمان`, `مُحَمَّد` with `محمد`.
    let iman = student_named(&db, "إِيمَان").await;
    assert!(ids_of(&first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "ايمان").await).contains(&iman));
    let mohamed = student_named(&db, "مُحَمَّد أَمِين").await;
    assert!(ids_of(&first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "محمد").await).contains(&mohamed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_latin_spelling_and_a_school_id_find_the_student() {
    let Some(db) = TestDb::start().await else { return };
    let mohamed = student_named(&db, "مُحَمَّد أَمِين").await;
    for query in ["Mohamed", "mohamed", "MOHAMED"] {
        let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, query).await;
        assert!(ids_of(&hits).contains(&mohamed), "{query}");
        assert_eq!(hits.iter().find(|h| h.student_id == mohamed).unwrap().matched_via, Some(MatchedVia::Student));
    }
    // The school ID, as typed in either letter case, finds that one student.
    let number: String = db.owner.query_one("SELECT school_number FROM students WHERE id = $1", &[&mohamed]).await.unwrap().get(0);
    for query in [number.clone(), number.to_lowercase()] {
        let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, &query).await;
        assert_eq!(ids_of(&hits), [mohamed], "{query}");
        assert_eq!(hits[0].matched_via, Some(MatchedVia::Student));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_name_finds_the_children_and_says_through_whom() {
    let Some(db) = TestDb::start().await else { return };
    let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "فاطمة بن علي").await;
    let found = ids_of(&hits);
    assert!(found.contains(&sids::STUDENT_AMINE) && found.contains(&sids::STUDENT_LEILA), "{found:?}");
    for hit in hits.iter().filter(|h| h.student_id == sids::STUDENT_AMINE || h.student_id == sids::STUDENT_LEILA) {
        assert_eq!(hit.matched_via, Some(MatchedVia::GuardianName));
        let via = hit.via.as_ref().expect("the guardian the hit matched through");
        assert_eq!(via.guardian_id, sids::GUARDIAN_FATIMA);
        assert_eq!(via.relationship, Some(domain::students::Relationship::Mother));
    }
    // A guardian's Latin spelling works too.
    assert!(ids_of(&first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "Fatima").await).contains(&sids::STUDENT_LEILA));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_four_or_more_digits_of_a_number_find_the_children_only_for_a_holder_of_contact_visibility() {
    let Some(db) = TestDb::start().await else { return };
    let desk = sids::MEMBERSHIP_SIDR_DESK;
    // Fatima's number is +213555112233; she is the mother of أمين and ليلى.
    for query in ["112233", "2233", "0555 11 22 33", "+213555112233", "555112233"] {
        for who in [ids::MEMBERSHIP_SIDR_DIRECTOR, desk] {
            let hits = first_page(&db, who, query).await;
            let found = ids_of(&hits);
            assert!(found.contains(&sids::STUDENT_AMINE) && found.contains(&sids::STUDENT_LEILA), "{query}: {found:?}");
            for hit in hits.iter().filter(|h| h.student_id == sids::STUDENT_AMINE) {
                assert_eq!(hit.matched_via, Some(MatchedVia::GuardianPhone), "{query}");
                assert_eq!(hit.via.as_ref().map(|v| v.guardian_id), Some(sids::GUARDIAN_FATIMA));
            }
        }
        // Yusuf, the administrator without the grant, finds nobody by a number: the query is a
        // number, so it must not match a name or reveal that the number exists.
        assert!(first_page(&db, ids::MEMBERSHIP_SIDR_YUSUF, query).await.is_empty(), "{query} without contact_visibility");
    }
    // Three digits are no number.
    assert!(first_page(&db, desk, "233").await.is_empty());
    // The grant is read at the time of the request: revoke the desk's and the same query finds nothing.
    access_tests::family::revoke_desk_grant(&db.owner).await;
    assert!(first_page(&db, desk, "112233").await.is_empty(), "a revoked grant stops number search at once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_unrelated_guardians_who_share_a_number_each_find_their_own_child_and_a_number_grants_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "660077").await;
    // Both guardians hold the family number: each is found through their own link and the search
    // reports the guardian, never one family's child under the other's name.
    assert_eq!(hits.len(), 2, "{hits:?}");
    let names: Vec<String> = hits.iter().filter_map(|h| h.via.as_ref()?.name_ar.clone()).collect();
    assert!(names.contains(&"حكيم بلعيد".to_string()) && names.contains(&"سامية الطاهري".to_string()), "{names:?}");
    assert!(hits.iter().all(|h| h.matched_via == Some(MatchedVia::GuardianPhone)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_finds_only_the_students_in_reach_and_nothing_else_by_any_query() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    let teacher = sids::MEMBERSHIP_SIDR_TEACHER2;
    let mohamed = student_named(&db, "مُحَمَّد أَمِين").await;
    let iman = student_named(&db, "إِيمَان").await;
    // Before any assignment the teacher reaches nobody.
    assert!(first_page(&db, teacher, "").await.is_empty());
    assert!(first_page(&db, teacher, "محمد").await.is_empty());

    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, teacher, &[mohamed, sids::STUDENT_AMINE]).await;
    let all = first_page(&db, teacher, "").await;
    let mut found = ids_of(&all);
    found.sort();
    let mut want = vec![mohamed, sids::STUDENT_AMINE];
    want.sort();
    assert_eq!(found, want, "exactly the students of the group");
    // A student outside the group is not found by name, school ID or guardian.
    assert!(first_page(&db, teacher, "إيمان").await.is_empty());
    assert!(!ids_of(&first_page(&db, teacher, "").await).contains(&iman));
    // Guardian names work inside the reach: فاطمة is أمين's mother, and ليلى (not in reach) is absent.
    let by_guardian = ids_of(&first_page(&db, teacher, "فاطمة").await);
    assert_eq!(by_guardian, [sids::STUDENT_AMINE]);
    // No number search without the grant, and a number of a student outside the reach is no clue.
    assert!(first_page(&db, teacher, "112233").await.is_empty());

    // With the grant but no reach to the family, the number finds nothing; with reach it finds أمين.
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) VALUES (app.uuid_v7(), $1, $2, 'contact_visibility', $3, 'test')",
            &[&ids::SIDR, &teacher, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(ids_of(&first_page(&db, teacher, "112233").await), [sids::STUDENT_AMINE], "ليلى is not in reach");
    assert!(first_page(&db, teacher, "660077").await.is_empty());

    // Ending the assignment removes the reach at once (constitution III: re-checked on every read).
    db.owner.execute("UPDATE teaching_assignments SET ends_on = current_date, ended_reason = 'test' WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    assert!(first_page(&db, teacher, "").await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amina_as_a_teacher_has_no_reach_to_her_daughter_and_as_a_guardian_reaches_no_directory() {
    let Some(db) = TestDb::start().await else { return };
    clear_fixture_reach(&db.owner, ids::SIDR).await;
    // She teaches other children; سلمى is in a group another teacher teaches.
    let mohamed = student_named(&db, "مُحَمَّد أَمِين").await;
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, &[mohamed]).await;
    give_reach(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, sids::MEMBERSHIP_SIDR_TEACHER2, &[sids::STUDENT_SALMA]).await;
    let hits = first_page(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "").await;
    assert_eq!(ids_of(&hits), [mohamed]);
    assert!(first_page(&db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "سلمى").await.is_empty());
    // Her guardian context never gets a directory, even from the statement itself.
    assert!(first_page(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "").await.is_empty());
    assert!(first_page(&db, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "سلمى").await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paging_is_stable_over_the_three_sort_keys() {
    let Some(db) = TestDb::start().await else { return };
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let everyone = search(&db, director, "", 100, None, &[]).await;
    assert!(everyone.next.is_none());
    // 32 enrolled students and the applicant of the lifecycle fixtures (002 US5); هدى is archived.
    assert_eq!(everyone.items.len(), 33, "Sidr has 32 enrolled students and one applicant");

    for size in [7_i64, 25] {
        let mut collected = Vec::new();
        let mut cursor: Option<Cursor> = None;
        let mut pages = 0;
        loop {
            let page = search(&db, director, "", size, cursor.as_ref(), &[]).await;
            assert!(page.items.len() as i64 <= size);
            collected.extend(ids_of(&page.items));
            pages += 1;
            match page.next {
                Some(next) => {
                    // The cursor survives the trip through its text form (a URL).
                    cursor = Some(Cursor::decode(&next.encode()).expect("a cursor decodes"));
                }
                None => break,
            }
            assert!(pages < 20, "paging does not end");
        }
        assert_eq!(collected, ids_of(&everyone.items), "page size {size}: the same order, no repeats, no gaps");
    }
    // The default page size is 25, so 33 students take two pages; a limit above 100 is clamped.
    assert_eq!(search(&db, director, "", 25, None, &[]).await.items.len(), 25);
    assert_eq!(search(&db, director, "", 10_000, None, &[]).await.items.len(), 33);
    // Two students with the same name (the two `نور الدين`) keep a stable order by id.
    let twins = search(&db, director, "نور الدين", 1, None, &[]).await;
    let second = search(&db, director, "نور الدين", 1, twins.next.as_ref(), &[]).await;
    assert_ne!(ids_of(&twins.items), ids_of(&second.items));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn names_that_start_with_the_query_come_first() {
    let Some(db) = TestDb::start().await else { return };
    // `محمد` starts one name and is the second word of none; `امين` starts «أمين بن علي» and ends «محمد امين».
    let hits = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "امين").await;
    let first = hits.first().expect("hits");
    assert!(first.name_ar.as_deref().is_some_and(|n| arabic_starts_with(n, "ا")), "{:?}", first.name_ar);
    let mohamed = student_named(&db, "مُحَمَّد أَمِين").await;
    let pos = |id| hits.iter().position(|h| h.student_id == id).expect("found");
    assert!(pos(sids::STUDENT_AMINE) < pos(mohamed), "«أمين بن علي» starts with the query; «محمد أمين» does not");
}

fn arabic_starts_with(name: &str, letter: &str) -> bool {
    flattened(name).starts_with(letter)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_from_the_other_school_matches_even_for_a_number_shared_across_schools() {
    let Some(db) = TestDb::start().await else { return };
    // Fatima's number belongs to a Nour guardian too. Each school finds only its own children.
    let sidr_ids: Vec<Uuid> = db.owner.query("SELECT id FROM students WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().iter().map(|r| r.get(0)).collect();
    let nour_ids: Vec<Uuid> = db.owner.query("SELECT id FROM students WHERE school_id = $1", &[&ids::NOUR]).await.unwrap().iter().map(|r| r.get(0)).collect();
    let in_sidr = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "112233").await;
    assert!(!in_sidr.is_empty() && ids_of(&in_sidr).iter().all(|id| sidr_ids.contains(id)));
    let in_nour = first_page(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, "112233").await;
    assert!(!in_nour.is_empty(), "the Nour director holds the grant and finds the Nour guardian's children");
    assert!(ids_of(&in_nour).iter().all(|id| nour_ids.contains(id)), "{in_nour:?}");
    // A Sidr name is unknown in Nour, and a Nour name in Sidr.
    assert!(first_page(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, "أمين بن علي").await.is_empty());
    assert!(first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "تلميذ").await.is_empty());
    // Nour's administrator holds no grant: the shared number finds nobody there either.
    assert!(first_page(&db, sids::MEMBERSHIP_NOUR_ADMIN, "112233").await.is_empty());
    // And the school ID `N26-001` is Nour's alone.
    assert!(first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "N26-001").await.is_empty());
    assert_eq!(first_page(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, "N26-001").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archived_students_are_absent_unless_asked_for() {
    let Some(db) = TestDb::start().await else { return };
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let name = "أمين بن علي";
    assert!(ids_of(&first_page(&db, director, name).await).contains(&sids::STUDENT_AMINE));
    db.owner.execute("UPDATE students SET status = 'withdrawn' WHERE id = $1", &[&sids::STUDENT_AMINE]).await.unwrap();
    assert!(!ids_of(&first_page(&db, director, name).await).contains(&sids::STUDENT_AMINE), "withdrawn students leave the default list");
    let archived = search(&db, director, name, 25, None, &[StudentStatus::Withdrawn, StudentStatus::Graduated]).await;
    assert_eq!(ids_of(&archived.items), [sids::STUDENT_AMINE]);
    let all = search(&db, director, name, 25, None, &[StudentStatus::Applicant, StudentStatus::Enrolled, StudentStatus::Withdrawn, StudentStatus::Graduated]).await;
    assert!(ids_of(&all.items).contains(&sids::STUDENT_AMINE));
    // A guardian's number still finds the sibling but not the withdrawn child.
    let by_number = first_page(&db, director, "112233").await;
    assert!(!ids_of(&by_number).contains(&sids::STUDENT_AMINE) && ids_of(&by_number).contains(&sids::STUDENT_LEILA));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_attention_flags_name_what_the_office_has_to_do() {
    let Some(db) = TestDb::start().await else { return };
    let on = today(&db.owner).await;
    // A student with no guardian at all.
    let (person, student) = (access_tests::new_id(), access_tests::new_id());
    db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("طالب بلا ولي"), name_latin: None, email: None }).await.unwrap();
    db.owner
        .execute(
            "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) VALUES ($1, $2, $3, 'S26-900', 'male', DATE '2015-05-05', 'enrolled', $4, $5)",
            &[&student, &ids::SIDR, &person, &on, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let hit = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "طالب بلا ولي").await.into_iter().next().expect("found");
    assert_eq!(hit.attention, [Attention::NoGuardian, Attention::NoPhone, Attention::NoPayer]);
    // A seeded child with a payer and a number, none verified at the desk.
    let amine = first_page(&db, ids::MEMBERSHIP_SIDR_DIRECTOR, "أمين بن علي").await.into_iter().find(|h| h.student_id == sids::STUDENT_AMINE).unwrap();
    assert_eq!(amine.attention, [Attention::UnverifiedPhone, Attention::UnverifiedLink]);
    assert_eq!(amine.primary.as_ref().map(|p| p.guardian_id), Some(sids::GUARDIAN_FATIMA));

    // The filter lists only the flagged ones.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = students(&req.tx, &StudentSearch { q: "", statuses: &[], attention: Some(Attention::NoGuardian), cursor: None, limit: 25, today: on, scope: Scope::School, through_guardians: true }).await.unwrap();
    // The seeded applicant has no guardian either (002 US5 fixtures).
    let flagged = ids_of(&page.items);
    assert_eq!(flagged.len(), 2, "{flagged:?}");
    assert!(flagged.contains(&student) && flagged.contains(&sids::STUDENT_APPLICANT));
    // The enrolment queue shows it too, and never more than twenty.
    let queue = db::search::queue(&req.tx, on).await.unwrap();
    assert!(queue.iter().any(|h| h.student_id == student) && queue.len() <= 20);
}
