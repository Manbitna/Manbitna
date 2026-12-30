//! 005 FR-017. Default-deny age policy and self-only private student enquiries.

use access_tests::{TestDb, new_id};
use db::inbox::{self, NewThread, Refusal, Settings};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn student_questions_require_an_enabled_age_band_and_the_callers_own_record() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let account = new_id();
    let membership = new_id();
    db.owner
        .execute(
            "INSERT INTO accounts (id, email) VALUES ($1, 'salma.student@example.test')",
            &[&account],
        )
        .await
        .unwrap();
    db.owner.execute(
        "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
         VALUES ($1, $2, $3, $4, 'student', 'active', current_date)",
        &[&membership, &ids::SIDR, &family::PERSON_SALMA, &account],
    ).await.unwrap();

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, membership).await;
    let target = || NewThread::OfficeEnquiry {
        child: family::STUDENT_SALMA,
    };
    let body = "أين تقام الحصة؟";
    assert!(matches!(
        inbox::start_thread(&req, target(), body, None, new_id()).await,
        Err(Refusal::Forbidden)
    ));
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let settings = Settings {
        student_question_ages: vec![(6, 18)],
        ..Settings::default()
    };
    inbox::set_settings(&req, &settings, new_id())
        .await
        .unwrap();
    assert_eq!(
        inbox::get_settings(&req)
            .await
            .unwrap()
            .student_question_ages,
        settings.student_question_ages
    );
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, membership).await;
    let other = NewThread::OfficeEnquiry {
        child: family::STUDENT_AMINE,
    };
    assert!(matches!(
        inbox::start_thread(&req, other, body, None, new_id()).await,
        Err(Refusal::Forbidden)
    ));
    let thread = inbox::start_thread(&req, target(), body, None, new_id())
        .await
        .unwrap();
    assert!(
        inbox::get_thread(&req, thread, None, 25)
            .await
            .unwrap()
            .thread
            .can_reply
    );
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    inbox::set_settings(&req, &Settings::default(), new_id())
        .await
        .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, membership).await;
    assert!(
        !inbox::get_thread(&req, thread, None, 25)
            .await
            .unwrap()
            .thread
            .can_reply
    );
    assert!(matches!(
        inbox::send_thread_message(&req, thread, body, new_id()).await,
        Err(Refusal::Forbidden)
    ));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn student_notices_stay_in_the_addressed_group_and_exact_student_role() {
    use domain::inbox::{Flags, GroupRecipients, Selection};
    use seed::scheduling::groups::ids as group;

    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE group_enrolments SET ends_on = current_date, ended_reason = 'fictional test roster'
         WHERE school_id = $1 AND group_id = $2 AND student_id = $3 AND ends_on IS NULL",
        &[&ids::SIDR, &group::SIDR_SECOND_B, &family::STUDENT_LEILA],
    ).await.unwrap();
    let mut memberships = Vec::new();
    for (person, email) in [
        (family::PERSON_SALMA, "salma-inbox@example.test"),
        (family::PERSON_LEILA, "leila-inbox@example.test"),
    ] {
        let membership = new_id();
        db.owner
            .execute(
                "WITH assigned AS (
                INSERT INTO accounts (id, email) VALUES (app.uuid_v7(), $3) RETURNING id
             )
             INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
             SELECT $1, $2, $4, id, 'student', 'active', current_date - 1 FROM assigned",
                &[&membership, &ids::SIDR, &email, &person],
            )
            .await
            .unwrap();
        memberships.push(membership);
    }
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = access_tests::inbox::publish(
        &req,
        Selection::Groups {
            ids: vec![group::SIDR_SECOND_B],
            recipients: Some(GroupRecipients::Students),
        },
        Flags {
            request_acknowledgement: true,
            ..Flags::default()
        },
    )
    .await;
    req.commit().await.unwrap();

    let salma = db.act_as(&mut conn, memberships[0]).await;
    assert!(
        inbox::get_notice(&salma, notice.id)
            .await
            .unwrap()
            .unwrap()
            .is_recipient
    );
    for event in [
        inbox::ReceiptEvent::Opened,
        inbox::ReceiptEvent::Acknowledged,
    ] {
        inbox::record_receipt(&salma, notice.id, 1, new_id(), event)
            .await
            .unwrap();
    }
    assert!(matches!(
        inbox::start_thread(
            &salma,
            NewThread::TeacherContact {
                child: family::STUDENT_LEILA,
                guardian: family::GUARDIAN_FATIMA,
            },
            "إلى طالب آخر", None,
            new_id())
        .await,
        Err(Refusal::Forbidden)
    ));
    salma.commit().await.unwrap();

    for membership in [memberships[1], ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN] {
        let req = db.act_as(&mut conn, membership).await;
        assert!(inbox::get_notice(&req, notice.id).await.unwrap().is_none());
        req.commit().await.unwrap();
    }
}

/// 005 FR-017: an adult learner writes to the office whatever the school's age bands say, even with no settings;
/// a minor outside them does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_adult_learner_may_always_write_to_the_office_about_themself() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let (account, membership) = (new_id(), new_id());
    db.owner.execute("INSERT INTO accounts (id, email) VALUES ($1, 'adult.student@example.test')", &[&account]).await.unwrap();
    db.owner.execute(
        "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
         VALUES ($1, $2, $3, $4, 'student', 'active', current_date)",
        &[&membership, &ids::SIDR, &family::PERSON_SALMA, &account],
    ).await.unwrap();
    db.owner.execute("DELETE FROM inbox_settings WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    let mut conn = db.app().await;
    for adult in [false, true] {
        db.owner.execute("UPDATE students SET adult_learner = $2 WHERE id = $1", &[&family::STUDENT_SALMA, &adult]).await.unwrap();
        let req = db.act_as(&mut conn, membership).await;
        assert_eq!(!inbox::question_children(&req).await.unwrap().is_empty(), adult, "adult learner: {adult}");
        let sent = inbox::start_thread(&req, NewThread::OfficeEnquiry { child: family::STUDENT_SALMA }, "سؤال", None, new_id()).await;
        match sent {
            Ok(_) => assert!(adult),
            Err(refusal) => assert!(!adult && matches!(refusal, Refusal::Forbidden)),
        }
        // Never about somebody else.
        if adult {
            let other = inbox::start_thread(&req, NewThread::OfficeEnquiry { child: family::STUDENT_AMINE }, "سؤال", None, new_id()).await;
            assert!(matches!(other, Err(Refusal::Forbidden)));
        }
        req.commit().await.unwrap();
    }
}
