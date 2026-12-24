# Tasks: Public privacy policy page

Scope: spec Status line. Tests: one route test, the existing i18n key test.

- [x] T001 [US1] Write the policy text as `privacy-*` keys in `locales/ar.ftl`, `fr.ftl`, `en.ftl` (13 sections of FR-005, operator, contact, version 1 and date; FR-003, FR-004, FR-007); add `privacy-` to the every-language key test in `tools/i18n-export/src/main.rs`; run `cargo run -p i18n-export`
- [x] T002 [US1] Add `crates/app/src/web/privacy.rs` (GET `/privacy`, `?lang=` then Accept-Language then Arabic) and `crates/app/templates/pages/privacy.html` (sections, language switch, print-friendly); merge in `web/mod.rs` (FR-001, FR-002)
- [x] T003 [US1] Test `crates/app/tests/privacy.rs`: 200 without session, ar rtl default, `?lang=fr`/`en` ltr, Accept-Language, unknown lang falls back, all 13 section headings present per language
- [x] T004 [P] [US2] Android: "Privacy policy" link on the sign-in screen and the account screen opening `/privacy?lang=` in the browser (FR-009)
- [x] T005 [P] [US2] iPhone: the same on `SignInView` and `AccountView` (FR-009)
- [x] T006 [P] End each `full_description.txt` with the policy address (FR-010); keep `StoreListingTest` green
- [x] T007 [P] `privacy@manbitna.com` forward: `cloudflare_email_routing_settings`, `_dns`, `_address`, `_rule` in `infra/modules/cloudflare`, gated on a non-empty `privacy_forward_to`, wired from secret `PRIVACY_FORWARD_TO` in production and `infra.yml`; runbook line in `infra/README.md`
- [x] T008 (route test, i18n test, Android compile and listing test green; iPhone build not run, founder call) Verify: `cargo test -p app --test privacy`, `cargo test -p i18n-export`, Android compile + listing test, Swift build if available
- [x] T009 [US3] Version 2 of the policy in `locales/*.ftl` (`privacy-v2-*`: the changed sentences only, so version 1 is untouched), effective 2026-12-24 (FR-005, FR-006, FR-013)
- [x] T010 [US3] `/privacy` shows version 2 with what changed and a link to version 1, `?version=1` shows version 1 marked as no longer in effect, an unknown version is a 404 with a link back; route tests (FR-011)
