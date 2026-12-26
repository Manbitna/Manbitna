# 052 · Validation guide

## Check the design now

Run from the repository root with an OpenAPI validator available. The [approved prototype](../../design/mockups/052-online-course/index.html) works from disk. It simulates the call and does not request microphone access.

```sh
openapi-spec-validator specs/052-online-course/contracts/openapi.yaml
git diff --check
```

Check that all nine operations have distinct IDs, authenticated membership scope, error responses and matching [room rules](contracts/room.md). Verify that only admission can return a token.

## Web simulator

Run the demo devserver as described in the [repository README](../../README.md). As director, open school settings and enable voice lessons. Switch to teacher and use **Start a voice lesson** on Home or in an assigned group. Select the whole group or choose a pupil. Use the guardian's Home or linked child's page to find the invitation. A copy's role picker ends its previous sign-in. The focused integration test uses separate authorised sessions in the same fictional copy to exercise the teacher and guardian call controls together.

```sh
MANBITNA_REQUIRE_DB=1 cargo test -p app --features demo --test demo_mailbox voice_simulation_uses_the_web_roster_and_copy_mailbox
```

The test uses the real router and migrations with the disposable database configured by DATABASE_URL_OWNER. It exercises start and replay, mailbox-only delivery, child access, joining muted, takeover, the speaking turn and closure. The simulated audio meter uses fictional levels and never opens a microphone.

## Run after implementation

Use the repository toolchains and a migrated disposable PostgreSQL database with both fictional schools. The following voice-specific test targets are planned. Database tests must fail if the database is missing.

```sh
: "${DATABASE_URL_OWNER:?Set the disposable database owner URL}"
export MANBITNA_REQUIRE_DB=1
cargo test -p domain voice
cargo test -p access-tests --test access -- voice_lessons:: request_context:: demo_functions:: demo_template::
cargo test -p app --test voice_lessons
cargo test -p app --features demo --test demo_mailbox
cargo run -p i18n-export
cargo test -p i18n
cargo run -p tokens -- parity
docker compose up --build
```

Run the 052 Android and iPhone test classes and the web voice and budget suites for changes on those surfaces. Use separate sessions for teacher, guardian and pupil in the same fictional workspace. Keep a second school open for isolation checks.

1. Enable the school policy as director. Start from Home, cancel, then open the same group under «مجموعاتي». Select three of five. Change the roster before confirmation and require review. Repeat with all pupils. Race two starts and confirm one host, room and reservation.
2. Fail the host connection. Expect no alerts. Connect successfully and replay the callback. Inspect the demo mailbox for one start per eligible child, role, account and enabled channel. Revoke a relationship before dispatch. Confirm the revoked recipient receives nothing. Check SC-001 and SC-002 in the approved trial.
3. Switch siblings on Home. Try another school, an unrelated child, an expired substitute, an unselected classmate, a teacher-parent in the wrong role and an old invitation. Check denied responses and absence of identifying details. Reject a second device until confirmed handoff.
4. Join muted without granting microphone permission. Raise two hands, offer one turn, accept and switch turns. Verify only one pupil publishes. Test mute, silence, reduced motion and Arabic screen-reader labels. Verify no real media or external delivery in demo.
5. Interrupt a pupil ten times. Each retry checks current rights and starts muted. Remove the speaker mid-turn and revoke the host's cover. Drop the host and test return at 59 seconds and expiry at 60. Repeat near the original deadline. Close for everyone and verify no later join, reminder, recording, attendance or pay changes.
6. Set quota one second below, exactly at and one second above the required reservation. Test simultaneous requests, month rollover, delayed provider accounting and failed closure. Only covered starts succeed. Preserve holds on unknown usage.

## Public demo abuse checks

Use a fresh demo copy and a controlled clock. Start and end two lessons. Race two valid starts for different teachers and groups in the same copy. Only one may create the third lesson. The other returns 429 with the remaining wait. Repeat after changing roles and devices. Verify no fourth lesson, invitation or mailbox entry. Reopen, join and end the third lesson while limited. A duplicate request must not consume a slot. At 599 seconds after the first creation expect one second left. At 600 seconds allow another start. Check a second copy has its own allowance.

Extend the demo mailbox wiring test with a provider spy that fails on any call. Exercise direct admission, attempted provider selection, policy enablement and callback requests. Assert no live provider, webhook handler, credential, microphone prompt, media connection or external alert. Verify the browser and both phone apps with network inspection. A regular school must never receive the demo throttle.

## Controlled provider rehearsal

Require an isolated staging allocation with an enforceable spending ceiling, synthetic identities and approved adult testers. Capture timings and counters only. No pupil data. Verify signed callback handling with invalid signatures, duplicates, reordered joins and leaves, transient failures and events for an old meeting generation.

Race normal joins from a pupil account and an eligible guardian. Verify exactly one credential is issued. Confirm takeover cannot issue a credential while the old admission is being removed. Use a synthetic second-peer event and verify the current generation is invalidated and revoked, stale events are ignored, and valid rejoin starts muted. Remove network access from the teacher while a pupil speaks and delay callbacks. Confirm immediate suspension at the provider. Check that SDK reconnect cannot restore publishing rights. Confirm the room stops at deadline during control-plane failure. Any failure blocks real use.

Measure the cold full call page including htmx, SDK and deferred chunks at 220 × 1024 gzip bytes maximum. Check Home, invitation, register and ordinary phone contact sheets at 30 × 1024 each. No media prefetch. Verify two-second usability, downloads below 15 MB, Worker CPU and subrequests, and SC-003 through SC-006. Repeat in the second school's palette and timezone. Run the rollback rehearsal in [the plan](plan.md) before enabling a school.
