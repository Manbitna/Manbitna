# 052 · Online course | Design review

[Open the prototype](index.html) · [Four-screen overview](overview.png)

Approved designs, round 1. See the [feature specification](../../../specs/052-online-course/spec.md) for the refined behaviour. These are simulated Arabic screens. No media, invitations, vendor accounts or product changes. Use the English scene bar to change viewpoint. Web, Android and iPhone share state. The first selected pupil plays the speaking role. Five pupils keep the example readable. The live scene assumes everyone invited has joined.

## Walkthrough

1. Teacher Home → assigned group → بدء حصّة صوتية. Offer the same action on the group page. This example starts a short revision immediately.
2. Choose the whole current class or tick a subset. Review the count before sending. Empty selection disables start. Use 046 search and selection for a full roster.
3. Guardian Home → selected child → join as that pupil. Switch to ليلى to see the uninvited sibling. Also surface the invitation on the child's page. Keep it out of الرسائل.
4. An enabled student account joins from its own Home card. 001 defaults to guardian access. Do not require a separate pupil login.
5. The pupil listens muted, raises a hand and explicitly enables the mic when permitted. Ask for microphone access only then. Denial leaves listening available.
6. Teacher live → grant the floor → Listening → turn on mic → Teacher live → end turn or confirm end for everyone. Only the teacher gets the roster.
7. Reconnect repeats admission and starts muted. Remove stale invitations and refuse access if eligibility changed.
8. End closes the room. Keep 004 attendance and teacher pay independent.

## Open decisions and recommendations

- **What counts as a course?** Start with a live session tied to an existing teaching group (003), 30 minutes in the example. Defer recurrence, content and replacing scheduled classes. Later attach the same room to a timetable occurrence. 039 creates group-wide expectations and notices. A subgroup call must never trigger those for everyone.
- **Who can start?** Current assigned teacher or valid cover within its window. Require school opt-in. Snapshot the audience at start and intersect with current eligibility on every read and join. Keep one connection per child with explicit handoff. Require a teacher present, suspend pupil audio on host loss and close after a short reconnect grace period.
- **Who hears whom?** Everyone hears the authorised speaker. Explain this before joining. No peer directory, chat, video, recording, transcript or file sharing. Validate whether one-to-one sessions and guardian-assisted participation are acceptable to the school before enabling them.
- **How are people alerted?** One optional start push per eligible account, role and child under 037/050 preferences, only invited students and verified guardians, deduplicated. Deep-link to the authenticated invitation. Home remains available without push. Offer independent opt-in email under 050, with an authenticated destination. Never include a provider URL or token.

## Delivery options

| Route | Fit |
| --- | --- |
| School-managed Meet or Zoom | Fastest rehearsal with fictional users. Use a fresh room, waiting room or host admission, locked cameras and end for all. A forwarded URL leaves Manbitna's access boundary. Verify account and device controls. [Meet video lock](https://support.google.com/meet/answer/11274707?hl=en-gb) and [Zoom Basic duration](https://support.zoom.com/hc/en/article?id=zm_kb&sysparm_article=KB0067966). |
| Managed audio via Cloudflare RealtimeKit | First technical trial. Use [Core SDKs](https://developers.cloudflare.com/realtime/realtimekit/humans/sdk-selection/) behind a small adapter. Keep Arabic controls and identities in Manbitna. Validate server-enforced speaking restrictions, participant metadata visibility and removal across clients. |
| Own media infrastructure | Defer. Operating signalling, relays, a media server, mobile reconnection and monitoring adds work for a two-person project. |

[Published pricing](https://developers.cloudflare.com/realtime/realtimekit/platform/pricing/) includes 10,000 audio-only participant minutes per account per month, then USD 0.0005 per minute. Configure **Audio** meeting type for both presets. Muting cameras alone does not set the rate. One teacher and 25 pupils for 45 minutes consume 1,170 minutes. Eight such lessons use 9,360. Twenty use 23,400, or USD 6.70 overage assuming no other usage. Reserve a conservative budget before starting, enforce a time cap and block paid usage pending a recorded decision.

## Before implementation

- Follow 052 specify → plan → tasks → analyze after design approval. Define OpenAPI first. Reuse 001 school context, 002 verified links, 003 groups, 004 cover and 012 family Home. Add session, selected audience, audit and admission state with tenant RLS. Preserve actor, time and reason. No audio storage.
- Rust Worker authorises each join, returns a meeting-specific token in memory and keeps provider credentials server-side. Media goes directly to the provider. Use opaque identifiers. Never put tokens in URLs, logs or 422 diagnostics. [Token expiry alone leaves active users connected](https://developers.cloudflare.com/realtime/realtimekit/faq/). Revoke on access changes, remove active participants and deactivate ended rooms. Test reconnect, duplicate devices, host loss and replay. Queue bulk work within Worker limits.
- Spike against 30 KB compressed JS per page, 15 MB app downloads, 2 s startup, 10 ms Worker CPU and 50 subrequests. Loading on demand helps Home but does not exempt the call page. If over budget, stop for a design or constitution decision. Test weak Android networks, iPhone audio routing, permission denial and Arabic screen readers. Validate provider retention, processing locations, child privacy and Algerian transfer approval before real use. Declare infrastructure via OpenTofu.
- Test unrelated pupil, unselected classmate, sibling under another payer, expired cover, revoked guardian, teacher-parent role switch, second school and cancelled room. Seed fictional active and ended rooms, cover demo_template, and use a fake media adapter and demo mailbox for outbound notifications. No real demo calls.
- Match web, Android and iPhone (017 parity), use Fluent and school preferences, and review Arabic with staff. Assess MCP parity for authorised discovery and status only. Keep microphone consent, joining and room tokens in interactive clients.

## Review outcome

- Approved screens (decided, founder, round 1). The audio view should reflect sound changes and students must receive direct start notifications (decided, founder, round 1). The approved static illustration remains a design reference. FR-012 describes live motion, silence and reduced motion.
- Teacher entry is My groups → group header → Start voice lesson, plus the Home shortcut (FR-002).
- Recording recommendation, pending a separate decision. Leave it off for launch. If replay is needed, start with an explicitly opted-in teacher-only recap. [Selected audio tracks](https://developers.cloudflare.com/realtime/realtimekit/recording-guide/track-recording/) require specifying the teacher, since omitting the selection includes everyone. Fail closed if selection is unavailable. Verify track-specific billing and storage before adopting. Require visible notice, consent review, authenticated playback, revocation and automatic expiry.
- For comparison, one mixed audio export per lesson at [published rates](https://developers.cloudflare.com/realtime/realtimekit/platform/pricing/) includes 100 minutes per month then costs USD 0.003 per minute. Twenty 45-minute lessons would add USD 2.40 for export alone, assuming the full allowance is available. This estimate excludes storage and playback and does not price separate tracks.
