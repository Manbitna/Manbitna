# Design review
Open [the prototype](../../design/mockups/031-school-conversations/index.html) in a browser. Use fictional text. Reload to reset.

1. Find the departure answer. Mark a question useful and reply. Open the lock, type a draft and switch back. Check the draft stays private.
2. Open the trip group, vote, quote a message and mute. Create a group and combine overlapping audiences.
3. Publish as the teacher with discussion enabled. Close the discussion and verify private contact remains. Repeat with the default policy.
4. Open the partnership preview from group creation. It cannot issue invitations.
5. Repeat at phone width using the back arrow to reach the list.

For the sender view open ورشة الخطّ العربي. Answer a question as the publisher and open the separate incoming private reply.

Chromium walkthrough on 2026-12-15 at 1440, 390 and 320 CSS pixels covered separate drafts, private send, public reply and vote, group poll and quote, combining segments, sender answer, closure, private access after closure and the partnership storyboard. No horizontal overflow observed. This single-person simulation shows one incoming private thread. It cannot validate real permissions, moderation enforcement, delivery or remote synchronisation.

## Runnable validation

```bash
# 1. Domain & app unit + integration tests (includes live WS & demo mailbox)
cargo test -p domain conversations
cargo test -p app --test conversations
cargo test -p app --test demo_mailbox

# 2. Database access, RLS, tenant isolation, rejoin history floor, demo coverage
cargo test -p access-tests --test access -- conversations::
cargo test -p access-tests --test access -- demo_template::
cargo test -p access-tests --test access -- tenant_isolation::

# 3. Worker Wasm build & wrangler deployment rendering
cargo check -p worker@0.1.0 --target wasm32-unknown-unknown
python3 tools/deploy/test-render-wrangler.py

# 4. CSS/JS budgets, Fluent i18n export & Android/iPhone parity
cargo run -q -p tokens -- build && cargo run -q -p tokens -- verify && cargo run -q -p tokens -- budget && cargo run -q -p tokens -- parity
./ios/ManbitnaAPI/sync-contracts.sh --check

# 5. Native mobile unit tests
(cd android && ./gradlew :app:testDebugUnitTest --tests "com.manbitna.app.conversations.*")
DD=/tmp/mb-dd-031 ./ios/scripts/xcb.sh test

# 6. Web E2E (RTL, draft separation, group chat, polls, live refresh)
npx playwright test tests/e2e/conversations.spec.ts
```

## Staging & school review checklist

See [checklists/validation.md](checklists/validation.md) for staging Durable Object hibernation/CPU measurements, physical Android/iPhone device checks, and Arabic-speaking school user review before enabling in production.
