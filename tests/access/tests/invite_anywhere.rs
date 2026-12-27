//! 055: what an inviter learns of a person's account, and only in their own school.

use access_tests::seed::{self, ids};
use access_tests::TestDb;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn account_states_never_reach_another_school() {
    let Some(db) = TestDb::start().await else { return };
    let amina: uuid::Uuid = db.owner.query_one("SELECT person_id FROM memberships WHERE id = $1", &[&ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap().get(0);
    let nour: uuid::Uuid = db.owner.query_one("SELECT person_id FROM memberships WHERE id = $1", &[&ids::MEMBERSHIP_NOUR_DIRECTOR]).await.unwrap().get(0);
    let _ = seed::AMINA_EMAIL;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let states = db::invitations::account_states(&req.tx, &[amina, nour]).await.unwrap();
    assert!(states.get(&amina).is_some_and(|row| row.has_account && row.has_email && row.pending.is_none()));
    assert_eq!(states.contains_key(&nour), amina == nour, "another school's person is not there");
}
