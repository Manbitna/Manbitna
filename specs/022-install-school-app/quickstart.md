# Validate 022 after implementation

Use a disposable local PostgreSQL database with the existing `DATABASE_URL_OWNER`
environment variable and `MANBITNA_REQUIRE_DB=1`. Install the workspace Rust and
Playwright prerequisites. Use only fictional Sidr and Nour fixtures. Never record
cookies, codes or real personal data.

## Automated checks

Run from the repository root with the test database available.

```sh
cargo run -p brand -- check
cargo test -p brand --test inventory
cargo test -p i18n
cargo test -p app --lib mail::
cargo test -p app --test jobs
cargo test -p app --test us1 --test http --test design --test navigation_us1
cargo test -p access-tests --test access -- school_hosts:: request_context:: students_link_access:: attendance_cover_access:: tuition::
cargo run -p tokens -- budget
npm ci
npx playwright install chromium
cargo test -p app --test us1 render_school_install_fixture
npx playwright test --project desktop --project phone school-install.spec.ts budget.spec.ts
```

- Exercise the real 014 router in `us1` with `site_at` and both fixture origins. Check
  [discovery](contracts/desktop.md) with and without cookies, mismatched hosts, changed
  branding and a missing logo. Check every role home and account, and the absence of
  desktop controls on generic surfaces. Fail on skipped DB checks.
- The ordinary devserver uses localhost without 014. Feed the browser suite the actual
  rendered install partial through a test fixture. Simulate prompt events, cancellation,
  no storage, standalone and mobile. Verify keyboard focus, RTL, alternate languages,
  blocked setup and the script budget. Do not equate simulation with an OS installation.

## Onboarding and native availability

1. Inspect both formats of the school invitation in the fictional outbox. Check one
   activation action and the setup note in Arabic, French and English. Check generic
   invitations and sign-in codes have no setup note. Older queue payloads still render.
2. With a fresh desktop profile, sign in, select a role if needed and view home.
   Reload or change role. The large offer should appear only once. From a different
   page, use the sidebar link just above the person card. It should open Account
   at the install controls, without invoking a prompt on navigation. Repeat in RTL
   and LTR. Use a second school origin to verify an independent introduction.
3. Check Android and iPhone web views with each of the four listing combinations.
   When a listing is unavailable, its disabled control says coming soon. Dismiss
   the card and reopen Account. Verify that publication allows a fresh suggestion.
   The test fixtures contain a fictional numeric ID. Never follow their store URLs.

### Activate a published app

Both platforms initially show previews. After confirming the official listing is
public in the intended region, update `PUBLISHED_STORES` in
`crates/app/src/layout.rs` through a reviewed change. Set `google_play` to true
for the existing Android package. For iPhone, set `apple_id` to
`std::num::NonZeroU64::new(...)` with the actual numeric listing ID. This is
distinct from the team and bundle identifier used for universal links. Enable
each independently. Re-run the checks above, deploy through the normal workflow
and check the destination on the corresponding device. No school configuration
is required. Reverting the release flag restores the preview.

## Physical installation matrix

Use two approved, trusted HTTPS fixture school hosts with production-style routing
and test mail access. The ordinary staging apex and demo cannot demonstrate this.
Record OS, browser versions, results and any unavailable scenarios in
`checklists/validation.md`. Run each row with installation allowed in a fresh profile.

| Computer | Browser | Manual route to check when the prompt is absent |
| --- | --- | --- |
| Windows | Edge | Apps menu, install site, then pin to taskbar |
| Windows | Chrome | Cast, save and share, install page as app |
| Mac | Edge | Apps menu, install site, then locate the app |
| Mac | Chrome | Cast, save and share, install page as app |
| Mac with macOS 14+ | Safari | File, Add to Dock |

1. From the signed-in school home, cancel, reload and retry from account. Check
   installation with the supplied instructions in under two minutes from home,
   including confirmation (SC-002). Check refusal and continued web use separately.
2. Quit the app, launch by icon, check school identity and window. Repeat with an
   expired session, a single role and multiple roles. Never resume an invitation
   or private record from the launcher. Inspect both app and browser after sign-out.
3. Install Nour beside Sidr in the same profile. Alternate ten launches per OS
   including local sign-out and revoked membership. Verify zero crossovers (SC-003).
   Request another school's record, an unrelated child, a sibling with another payer
   and an expired cover assignment. Verify denial and no data in errors. Change a
   logo and confirm stable destination even if the OS keeps the old artwork.
4. Use visible controls to visit a directory record and return, print a directory,
   save the printout as a PDF and check any available download, visit home, switch role and sign out. Verify
   external links show a distinct destination and a blocked install leaves work
   usable (SC-004). Verify the existing register offline flow and push still work.
5. Offer one setup session to five Arabic-speaking users with fictional accounts.
   The next day give no hints. Record anonymous completion times to the right
   school's sign-in, chooser or home. At least four must reach it in 30 seconds
   without search, links or typing an address (SC-001). Have Arabic-speaking school
   staff review the wording and shared-computer instructions.
6. Measure Worker CPU, database trips and subrequests for both new resources with
   logo and fallback. Measure home script bytes and slow-mobile usability against
   [the plan](plan.md). Record any pending evidence before making a release decision.
