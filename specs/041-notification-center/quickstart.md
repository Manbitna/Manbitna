# Quickstart: Verify Feature 041 After Implementation

## Local setup

Use the fictional demo and local Postgres setup in the [repository README](../../README.md). Run from the repository root with its configured owner/app databases and environment variables for DB checks.

```sh
docker compose up --build
```

Open the local demo, create a visit and enter the director persona. Use a second visitor or school fixture for isolation tests. No provider credentials are needed in demo.

## Automated checks

The new suite selectors below are the planned test entry points. Run them after implementation lands and supply the repository's real test database configuration so DB-backed suites do not skip.

```sh
cargo test -p domain notifications
cargo test -p access-tests --test access -- notification_center::
cargo test -p access-tests --test access -- notifications::
cargo test -p access-tests --test access -- staff_alerts::
cargo test -p app --test notification_center --test mcp --test demo_mailbox --test log_privacy
node --test crates/worker/tests/inbox_push.test.mjs
cargo run -p tokens -- parity
cargo run -p tokens -- budget
npm run e2e -- tests/e2e/notification-center.spec.ts tests/e2e/web-push-onboarding.spec.ts tests/e2e/notification-preferences.spec.ts tests/e2e/school-install.spec.ts
```

Run `ios/ManbitnaAPI/sync-contracts.sh`, `ios/scripts/lint.sh` and `ios/scripts/xcb.sh test`. On Android run `cd android && ./gradlew :api:test :app:testDebugUnitTest :app:verifyPaparazziDebug :app:compileDebugAndroidTestKotlin`, then the relevant device navigation/permission suites. Verify generated clients and parity register the same destination.

## Demo and access checks

1. **Find the center.** Web desktop uses the rail. Mobile web uses the Home row or More sheet. On native apps check Home after attention cards and School → School community, service search, and Back restoring position. Confirm the settings button reaches the shared preferences. At 320 CSS px, keep the full identity and hero controls usable in RTL.
2. **Exercise the event matrix.** Trigger each family in the [plan](plan.md). Check device-unregistered and optional-off recipients still see eligible entries. Reject an actor, role, unrelated child, expired substitute and second school as appropriate. Confirm generic suggestion entries have no badge contribution or preview.
3. **Separate reading from workflow.** Open a cover task, then mark all read. Change client or MCP session within the same membership. Verify an existing open item remains in Needs follow-up until resolved, read state stays personal and a newly projected event remains unread. Repeat bulk marking with the same command after a new event. Test simultaneous opens, job replay, 30-day cutoff, older pending items, and source access loss after showing a row.
4. **Exercise source navigation.** Open cover assignment, request tracking, behaviour note, grouped suggestion review and valid extra-session cancellation using typed or server-resolved links. Check stale or inaccessible source gets the same safe response as unknown. Confirm suggestion and behaviour access independently of the direction's visible center.
5. **Verify demo isolation.** Toggle push preference, register a fictional demo destination and send one eligible event through each existing carrier. Expect only isolated demo mailbox rows and zero provider calls. Ensure a second visitor has no access to the first visitor's feed, receipts or mailbox.

## Proactive onboarding checks

1. Sign in with an eligible role. Confirm the in-app offer appears and there is no system permission request until Enable. Press Later, reload, navigate between school pages and sign in again on the same origin. Confirm preferences can still enable delivery and onboarding stays dismissed.
2. Start from an already signed-in session, including reopening or foregrounding a previously loaded signed-in tab running the 041 shell. Confirm an unseen offer appears for that membership. Repeat with an active registration, a blocked browser, an unsupported browser and a temporary sender outage.
3. Switch accounts or roles on the same browser and repeat on a second school origin. Check that the offer state is scoped to the membership and that no prior registration is revived. On iOS/iPadOS, dismiss the browser-tab offer, install the school to Home Screen, open it and confirm the installed context can offer Enable independently.

## Staging rollout validation

Use fictional accounts and the existing [environment Web Push setup](../../infra/README.md#school-inbox-delivery). Confirm complete sender settings and queue/cron recovery, root and legacy service-worker registration behavior, correct per-school manifest and HTTPS. Use separate school origins and role memberships. Run actual sends on a supported physical Android browser and an iPhone installed from the browser using Add to Home Screen. Check a current desktop browser as well.

- On Android and desktop opt in on the website, close the page, trigger a generic notice and a staff or feature event relevant to the role, then tap each system alert after sign-in. On iPhone first check the installation guidance in the browser tab, then allow delivery from the installed school and repeat with the app closed.
- Check browser permission denied and later enabled, blocked settings recovery, opt-out in one role, sign-out, a different account on the same browser, changed subscription, invalid endpoint, role reassignments and second school origin. Check that the active-role flag, send target, authorized destination, and email fallback agree. Device decline or failure leaves the source available.
- Verify category preferences changed on web affect the same native membership. Verify existing urgent wording and native presentation, generic lock-screen privacy, strict school link scope, expiry, retry and existing email exclusions. Use the demo to cover classes outside the physical-device test.
- Measure p95 Worker CPU, database round trips, subrequests and compressed JS in signed-in Home, feed, open, mark-all, preferences and dispatch at representative workload. Verify every measured request meets the ceilings in [plan.md](plan.md), and check query plans for count and long-running follow-up paths. Record timings and daily estimates in the rollout evidence.
- Record Arabic-speaking school-user review, real-device outcomes and second-school suite. Preserve the existing privacy and real-data gates before production rollout.
