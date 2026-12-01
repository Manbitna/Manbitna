//! The caller's own account (feature 001 T067, T072; feature 009 T072): `app.my_account`,
//! `app.my_sessions` and `app.update_account_preferences` (migration 0013), through the
//! `crates/db` wrappers. The token is the proof; no school context is needed; nothing of another
//! account is reachable.

use access_tests::{TestDb, new_token_hash};
use db::account::{PreferencesError, PreferencesUpdate, my_account, my_sessions, update_preferences};
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_reads_and_changes_only_its_own_preferences() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let amina = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let yusuf = db.session_for(ids::MEMBERSHIP_SIDR_YUSUF).await;

    let before = my_account(&app, &amina).await.unwrap().expect("a live session");
    assert_eq!(before.account_id, ids::ACCOUNT_AMINA);
    assert_eq!(before.email, seed::AMINA_EMAIL);
    assert_eq!((before.preferred_language.as_deref(), before.appearance.as_str()), (None, "system"));
    assert_eq!(before.available_languages, ["ar", "fr"], "what her school enables");

    let dark = PreferencesUpdate { appearance: Some("dark".into()), ..PreferencesUpdate::default() };
    let after = update_preferences(&app, &amina, &dark).await.unwrap().expect("updated");
    assert_eq!((after.appearance.as_str(), after.preferred_language.as_deref()), ("dark", None));
    let french = PreferencesUpdate { preferred_language: Some(Some("fr".into())), ..PreferencesUpdate::default() };
    let after = update_preferences(&app, &amina, &french).await.unwrap().unwrap();
    assert_eq!((after.appearance.as_str(), after.preferred_language.as_deref()), ("dark", Some("fr")), "only what was sent changed");
    let back = PreferencesUpdate { preferred_language: Some(None), ..PreferencesUpdate::default() };
    assert_eq!(update_preferences(&app, &amina, &back).await.unwrap().unwrap().preferred_language, None);

    // A language no school of hers enables, an unknown one and an unknown appearance change nothing.
    for language in ["en", "de"] {
        let update = PreferencesUpdate { preferred_language: Some(Some(language.into())), ..PreferencesUpdate::default() };
        assert!(matches!(update_preferences(&app, &amina, &update).await, Err(PreferencesError::Language)), "{language}");
    }
    let odd = PreferencesUpdate { appearance: Some("sepia".into()), ..PreferencesUpdate::default() };
    assert!(matches!(update_preferences(&app, &amina, &odd).await, Err(PreferencesError::Appearance)));
    let still = my_account(&app, &amina).await.unwrap().unwrap();
    assert_eq!((still.appearance.as_str(), still.preferred_language.as_deref()), ("dark", None));

    // Yusuf is untouched by all of that; his schools together enable ar and fr.
    let his = my_account(&app, &yusuf).await.unwrap().unwrap();
    assert_eq!((his.appearance.as_str(), his.preferred_language.as_deref()), ("system", Some("fr")));
    let stored: String = db
        .owner
        .query_one("SELECT appearance FROM accounts WHERE id = $1", &[&ids::ACCOUNT_YUSUF])
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, "system");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_live_session_means_no_account_and_no_change() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let unknown = new_token_hash();
    assert!(my_account(&app, &unknown).await.unwrap().is_none());
    assert!(my_sessions(&app, &unknown).await.unwrap().is_empty());
    let update = PreferencesUpdate { appearance: Some("dark".into()), ..PreferencesUpdate::default() };
    assert!(update_preferences(&app, &unknown, &update).await.unwrap().is_none());

    let revoked = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    db.owner
        .execute("UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'sign out' WHERE token_hash = $1", &[&revoked])
        .await
        .unwrap();
    assert!(my_account(&app, &revoked).await.unwrap().is_none(), "a revoked session is not an account");
    assert!(update_preferences(&app, &revoked, &update).await.unwrap().is_none());
    let disabled = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    db.owner.execute("UPDATE accounts SET disabled_at = now() WHERE id = $1", &[&ids::ACCOUNT_SIDR_DIRECTOR]).await.unwrap();
    assert!(my_account(&app, &disabled).await.unwrap().is_none(), "a disabled account is refused");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_sessions_list_has_this_one_first_and_only_live_sessions_of_the_account() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    let phone = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let laptop = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let ended = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let other = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    db.owner
        .execute("UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'sign out' WHERE token_hash = $1", &[&ended])
        .await
        .unwrap();

    let listed = my_sessions(&app, &phone).await.unwrap();
    assert_eq!(listed.len(), 2, "the revoked one and another account's are not listed");
    assert!(listed[0].is_current && !listed[1].is_current, "this one first");
    assert!(listed.iter().all(|s| s.client == "web"));
    let from_laptop = my_sessions(&app, &laptop).await.unwrap();
    assert!(from_laptop[0].is_current);
    assert_eq!(from_laptop.len(), 2);
    assert_eq!(my_sessions(&app, &other).await.unwrap().len(), 1);
}
