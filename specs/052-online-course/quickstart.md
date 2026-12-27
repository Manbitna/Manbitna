# 052 · Validation guide

## Check the design now

Run from the repository root with an OpenAPI validator available. The [approved prototype](../../design/mockups/052-audio-session-redesign/index.html) works from disk. It simulates the call and does not request microphone access.

```sh
openapi-spec-validator specs/052-online-course/contracts/openapi.yaml
git diff --check
```

Check that all nine operations have distinct IDs, authenticated membership scope, error responses and matching [room rules](contracts/room.md). Verify that only admission can return a token.

## Session restart and recovery acceptance

Use a controlled school clock and a 10:00–11:00 session. Start from the register in one sheet. Confirm audio remains available at 10:35. Stop it, review a smaller audience and restart twice before 11:00. Each restart has a fresh room ID and the same session ID. Replay the original start, stop, grant, delayed cleanup and alert. None may change or join the latest broadcast. Check one alert per eligible recipient for each confirmed start. At 11:00 close audio and reject new starts. Repeat with earlier cover expiry, cancellation and revocation.

On web, Android and iPhone interrupt each role during speech. Verify immediate silence, accessible status, bounded retries and manual retry without overlap. Go offline and restore connectivity. Both roles return muted on fresh admission. The pupil needs a new offer and consent. Check no duplicate sends, no second host, no automatic takeover and no stale credential use. While offline, separately leave, revoke access, switch child, transfer the seat, stop or restart audio. Verify terminal handling and no automatic entry into a new broadcast.

## Forgotten connections · proposed timing fixtures

Use a long fictional session and a controlled clock. On all clients leave the room visible for 60 minutes without touching it. Expect no warning, no away deadline and no audio analysis. Test keyboard focus changes, overlays and split-screen while the room remains visible. Switch to another screen while connected. With proposed timings, expect no warning at 29:59 away, a two-minute countdown at 30:00 and one accessible reminder at 31:30. Return to the room at 31:59. Timers must clear immediately without a confirmation or microphone change.

Repeat with a hidden browser tab, locked Android device and background iPhone scene. Resume into another screen and show the actual time remaining. Suppress local notifications and suspend the app. At 32:00 continuously away verify server-side expiry of only that admission. The other participants stay connected even if the teacher timed out. A deliberate return starts muted. Explicit Leave ends admission immediately, including while offline.

Kill the client without a final signal. Reconcile missed visible renewals and orphaned peers. A brief network outage on a visible screen must follow ordinary muted recovery without an away warning. Replay an old device’s visibility event and expiry job after takeover. Neither may affect the new generation. Reject cross-child, wrong-role, stale and late updates. With all participants gone, advance 4:59 and confirm a return cancels closure. Empty the room again for 5:00 and verify closure. Session deadline and authority loss override grace periods. Check for zero extra alerts or attendance changes.

## Web simulator

Run the demo devserver as described in the [repository README](../../README.md). As director, open school settings and enable voice lessons. The current web pilot still starts from a group. For the revised flow, switch to teacher, open a scheduled session and choose **تشغيل الصوت** in the register or session details. Select the whole group or choose a pupil. Find **صوت مباشر** on that session in the invited child’s timetable or Home. A copy's role picker ends its previous sign-in. The focused integration test uses separate authorised sessions in the same fictional copy to exercise the teacher and guardian call controls together.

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

1. Enable the school policy as director. Open a scheduled session from Home, cancel the audio setup, then reopen the same occurrence from the timetable. Select three of five. Change the roster before confirmation and require review. Repeat with all pupils. Race two starts and confirm one host, room and reservation.
2. Fail the host connection. Expect no alerts. Connect successfully and replay the callback. Inspect the demo mailbox for one start per eligible child, role, account and enabled channel. Revoke a relationship before dispatch. Confirm the revoked recipient receives nothing. Check SC-001 and SC-002 in the approved trial.
3. Switch siblings on Home. Try another school, an unrelated child, an expired substitute, an unselected classmate, a teacher-parent in the wrong role and an old invitation. Check denied responses and absence of identifying details. Reject a second device until confirmed handoff.
4. Join muted without granting microphone permission. Raise two hands, offer one turn, accept and switch turns. Verify only one pupil publishes. Test mute, silence, reduced motion and Arabic screen-reader labels. Verify no real media or external delivery in demo.
5. Interrupt a pupil ten times. Each retry checks current rights and starts muted. Remove the speaker mid-turn and revoke the host's cover. Disconnect the teacher and verify fresh admission before the original deadline. Repeat after the deadline and verify refusal. Close for everyone and verify no later join, reminder, recording, attendance or pay changes.

## Public demo abuse checks

Use a fresh demo copy and a controlled clock. Use distinct eligible scheduled occurrences. Start and end audio on two of them. Race two valid starts for different teachers and groups in the same copy. Only one may create the third lesson. The other returns 429 with the remaining wait. Repeat after changing roles and devices. Verify no fourth lesson, invitation or mailbox entry. Reopen, join and end the third lesson while limited. A duplicate request must not consume a slot. At 599 seconds after the first creation expect one second left. At 600 seconds allow another start. Check a second copy has its own allowance.

Extend the demo mailbox wiring test with a provider spy that fails on any call. Exercise direct admission, attempted provider selection, policy enablement and callback requests. Assert no live provider, webhook handler, credential, microphone prompt, media connection or external alert. Verify the browser and both phone apps with network inspection. A regular school must never receive the demo throttle.

## Controlled provider rehearsal

Require staging with the school released (055, `infra/README.md` "Release flags"), synthetic identities and approved adult testers. Capture timings and counters only. No pupil data. Verify provider presence checks, duplicate-peer reconciliation and retries after a transient closure failure.

Race normal joins from a pupil account and an eligible guardian. Verify exactly one credential is issued. Confirm takeover cannot issue a credential while the old admission is being removed. Use a synthetic second-peer event and verify the current generation is invalidated and revoked, stale events are ignored, and valid rejoin starts muted. Verify a reconnect uses current authority and requires a fresh admission. Confirm the room stops at deadline during control-plane failure. Any failure blocks real use.

Measure the cold full call page including htmx, SDK and deferred chunks at 220 × 1024 gzip bytes maximum. Check Home, invitation, register and ordinary phone contact sheets at 30 × 1024 each. No media prefetch. Verify two-second usability, downloads below 15 MB, Worker CPU and subrequests, and SC-003 through SC-006. Repeat in the second school's palette and timezone. Run the rollback rehearsal in [the plan](plan.md) before enabling a school.
