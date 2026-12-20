# Validation Quickstart

Prerequisites: local development dependencies and fictional demo schools per repository README; signed Android test device and Apple Developer-signed iPhone for real push. Configure test credentials via CI/secret store, never in the repo. Complete provider setup through infrastructure code and documented exceptions.

1. After implementation run `cargo test -p access-tests --test access -- notifications::`, `cargo test -p app --test demo_mailbox`, and `cargo run -p tokens -- parity`; run the Android and iPhone test suites according to their READMEs. The access module must be added to `tests/access/tests/main.rs`.
2. In two demo schools, trigger each inventory event. Verify per-role defaults and category changes across devices; mandatory categories have no in-app off switch. Check mailbox isolation and that no external sender runs.
3. Test revoked guardianship, expired cover, different payer, second school, multi-role switching, sign-out, stale token, duplicate delivery, offline device and denied permission. Verify generic lock-screen copy and authorised destination only.
4. Submit a suggestion, record a decision, and save several progress entries. Verify the 15-minute grouping, directors/author/guardian eligibility and no private content or counts in pushes.
5. On staging test real FCM and APNs, permission denial and recovery, rotation, invalid token cleanup, and deep links with a signed physical device. Measure queue operations, Worker CPU and subrequests; document results and Arabic school review before release.
