//! Evidence views for feature 007 (`absence_evidence_v`, `cover_given_v`; feature 004 US2 T065; V30).

use access_tests::attendance::{Who, act_as, seed_both_schools, start};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_evidence_views_expose_school_scoped_absence_and_cover_facts() {
    let Some(db) = start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let mut app = db.app().await;

    // Sidr director sees Sidr's evidence only.
    {
        let req = act_as(&db, &mut app, Who::Director).await;
        let abs_ids: Vec<uuid::Uuid> = req
            .tx
            .query("SELECT absence_id FROM absence_evidence_v", &[])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(abs_ids.contains(&sidr.absence));
        assert!(!abs_ids.contains(&nour.absence));

        let cov_ids: Vec<uuid::Uuid> = req
            .tx
            .query("SELECT assignment_id FROM cover_given_v", &[])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(cov_ids.contains(&sidr.assignment));
        assert!(!cov_ids.contains(&nour.assignment));
    }

    // Nour director sees Nour's evidence only.
    {
        let req = act_as(&db, &mut app, Who::NourDirector).await;
        let cov_ids: Vec<uuid::Uuid> = req
            .tx
            .query("SELECT assignment_id FROM cover_given_v", &[])
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(cov_ids.contains(&nour.assignment));
        assert!(!cov_ids.contains(&sidr.assignment));
    }
}
