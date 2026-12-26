//! 005 FR-001, FR-005, FR-007 and FR-008. Office publication and role isolation.

use access_tests::{TestDb, new_id};
use db::inbox::{self, NoticeView};
use domain::inbox::{Content, Flags, Selection};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_audiences_and_pins_follow_the_addressed_role_and_school_day() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_AMINA],
    ).await.unwrap();

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = db::groups::today(&req).await.unwrap();
    let mut published = Vec::new();
    for (selection, pin_until) in [
        (Selection::TeachersOnly, today),
        (Selection::AllGuardians, today.pred_opt().unwrap()),
    ] {
        let content = Content {
            title: None, body: "إعلان من إدارة المدرسة".into(),
            flags: Flags {
                important: true,
                request_acknowledgement: true,
                pin_until: Some(pin_until),
                discussion_enabled: false,
            },
            selection,
        };
        let draft = inbox::create_draft(&req, new_id(), &content).await.unwrap();
        let preview = inbox::preview(&req, draft.id).await.unwrap();
        published.push(
            inbox::publish(
                &req,
                draft.id,
                draft.revision,
                &preview.audience_digest,
                new_id(),
            )
            .await
            .unwrap(),
        );
    }
    let enabled = [
        Selection::AllStaff,
        Selection::SelectedStaff(vec![ids::MEMBERSHIP_SIDR_AMINA_TEACHER]),
        Selection::Groups {
            ids: vec![seed::scheduling::groups::ids::SIDR_SECOND_B],
            recipients: Some(domain::inbox::GroupRecipients::Guardians),
        },
    ]
    .into_iter()
    .map(|selection| (selection, Flags::default()));
    for (selection, flags) in enabled {
        let notice = access_tests::inbox::publish(&req, selection, flags).await;
        assert!(
            !inbox::recipient_status(&req, notice.id, None, 25)
                .await
                .unwrap()
                .is_empty()
        );
    }
    let invalid = inbox::create_draft(
        &req,
        new_id(),
        &Content {
            title: None, body: "إعلان تجريبي".into(),
            flags: Flags::default(),
            selection: Selection::SelectedStaff(vec![ids::MEMBERSHIP_NOUR_DIRECTOR]),
        },
    )
    .await
    .unwrap();
    assert!(matches!(
        inbox::preview(&req, invalid.id).await,
        Err(inbox::Refusal::GroupUnavailable | inbox::Refusal::Missing)
    ));
    req.commit().await.unwrap();

    for (index, membership) in [
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
    ]
    .into_iter()
    .enumerate()
    {
        let req = db.act_as(&mut conn, membership).await;
        assert!(
            inbox::get_notice(&req, published[1 - index].id)
                .await
                .unwrap()
                .is_none()
        );
        let list = inbox::list_notices(&req, NoticeView::Received, None, None, 25)
            .await
            .unwrap();
        let item = list
            .items
            .iter()
            .find(|item| item.reference == published[index])
            .unwrap();
        assert_eq!(item.attribution_kind, "office");
        assert_eq!(item.pinned, index == 0);
        assert!(item.flags.important && item.flags.request_acknowledgement);
        req.commit().await.unwrap();
    }
}
