# Design review
Open [the prototype](../../design/mockups/031-school-conversations/index.html) in a browser. Use fictional text. Reload to reset.

1. Find the departure answer. Mark a question useful and reply. Open the lock, type a draft and switch back. Check the draft stays private.
2. Open the trip group, vote, quote a message and mute. Create a group and combine overlapping audiences.
3. Publish as the teacher with discussion enabled. Close the discussion and verify private contact remains. Repeat with the default policy.
4. Open the partnership preview from group creation. It cannot issue invitations.
5. Repeat at phone width using the back arrow to reach the list.

For the sender view open ورشة الخطّ العربي. Answer a question as the publisher and open the separate incoming private reply.

Chromium walkthrough on 2026-12-15 at 1440, 390 and 320 CSS pixels covered separate drafts, private send, public reply and vote, group poll and quote, combining segments, sender answer, closure, private access after closure and the partnership storyboard. No horizontal overflow observed. This single-person simulation shows one incoming private thread. It cannot validate real permissions, moderation enforcement, delivery or remote synchronisation.

## Planned delivery tests

After implementation use two fictional schools, an active teacher, an expiring substitute and a guardian. Use two devices on the same thread. Verify SC-004 under normal load, then repeat with the object evicted, the socket disabled, the last hint dropped and a lost HTTP response after commit. Compare stable IDs and order on both devices. Expire the substitute during hibernation and check the next fetch, queued alert, search and reconnect. Verify another school receives no frames or history. Switch roles and confirm stale pages and drafts clear. Repeat on each client with the second palette and digit style. Record budgets from research.md. These checks are pending implementation.
