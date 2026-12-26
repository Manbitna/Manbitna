# 052 · RealtimeKit feasibility

**Decision.** Use Cloudflare RealtimeKit Core for the proposed media adapter. Keep live rooms disabled until the tests below pass. A teacher must be able to stop a pupil speaking even when that pupil uses a different client. A successful call between two cooperative browsers proves little about this requirement.

## What the provider can do

| Evidence | Decision and consequence |
| --- | --- |
| [Audio calls](https://developers.cloudflare.com/realtime/realtimekit/audio-calls/) and [preset schema](https://developers.cloudflare.com/api/realtime/kit/presets/methods/create/) | Use dedicated voice presets with audio-room view. Check the actual preset and billed meeting type for every role. Disable video, screen share, chat, recording, transcription, profile edits and participant management. Only the server performs moderation. |
| [Core participants](https://developers.cloudflare.com/realtime/realtimekit/humans/core/remote-participants/) | Peers can inspect identifiers and labels. Generate random participant aliases for each admission. Never send real names, school or pupil IDs, emails, avatars or lesson titles to Cloudflare. Resolve aliases for the teacher in Manbitna. Inspect raw peer metadata for linkability. |
| [Stage management](https://developers.cloudflare.com/realtime/realtimekit/humans/core/stage-management/) | Webinar stage controls do not establish the same guarantees in Audio. Start with a listener who cannot publish. On consent, replace that admission with a speaker admission. Delete the old participant and confirm removal first. Test enforcement with a second client. Reject client-only mute as a permission boundary. |
| [Token and meeting FAQ](https://developers.cloudflare.com/realtime/realtimekit/faq/) | Tokens normally last 100 days. Set explicit short validity. Refresh leaves older tokens valid, expiry leaves active peers connected and automatic reconnect can reuse a token. Delete the participant to revoke all its tokens and eject it. Mark the meeting INACTIVE to eject everyone and prevent admission. Never reuse that meeting. |
| [Webhooks](https://developers.cloudflare.com/realtime/realtimekit/webhooks/) | Verify the raw signed body before parsing. First matching host join starts the lesson. Events provide evidence for recovery, not a synchronous media cutoff. Test late, duplicate and reordered events. |
| [Active speakers](https://developers.cloudflare.com/realtime/realtimekit/humans/core/display-active-speakers/) | A speaker change identifies a source. For continuous loudness sample the permitted local or remote audio track on device. Test the native SDKs separately. No samples leave the display logic. |

## Client budgets

The [SDK matrix](https://developers.cloudflare.com/realtime/realtimekit/humans/sdk-selection/) lists Web Core, Android Core and iOS RealtimeKit. Measure signed release downloads on both stores, including transitive WebRTC libraries. Check Android API 26 and iOS 17 compatibility, Bluetooth, audio interruptions, muted join without capture prompts and level access. Use no UI Kit or hosted iframe. Neither an iframe nor deferred loading grants a budget exception.

Measured the integrity-checked [2.2.0 npm package](https://registry.npmjs.org/@cloudflare/realtimekit/2.2.0) without installing it. Reproduce by extracting each file separately from the published tarball and compressing its bytes with gzip level 9 and mtime zero.

| File | Raw bytes | Gzip bytes |
| --- | ---: | ---: |
| dist/browser.js | 684563 | 167592 |
| dist/index.es.js | 931689 | 186374 |

These are alternative entry files. Either exceeds 30 KB alone. Test the actual shipped call page with htmx and all chunks counted. Keep Home and invitations free of media code. The owner approved 220 KB total for the dedicated call page on 2026-12-26. Constitution 1.15.0 keeps all other pages at 30 KB. The browser build leaves 57,688 bytes at the repository’s 1,024-byte KB before other scripts. Recheck with the repository gzip settings.

## Cost and supervision

[Pricing](https://developers.cloudflare.com/realtime/realtimekit/platform/pricing/) includes 10,000 audio-only participant minutes monthly per account and charges USD 0.0005 per excess minute. A 30-minute class of 25 pupils and one host consumes 780 minutes at full attendance. Twelve consume 9,360 before connection overhead. One more would exceed the free allocation. Staging and other uses of the same account reduce that headroom.

The FAQ confirms that two tabs using the same token are billed separately. A database uniqueness constraint cannot prevent this. Enforce one admission in Manbitna. Use short-lived tokens and revoke a participant if Cloudflare reports a second peer. Duplicate use may overlap until detection and removal. Confirm that speaking permissions, host supervision and the paid-usage boundary hold under that model. Prove a finite duration and spend bound during control-plane failure. App-side reservations alone cannot supply it. Until demonstrated, issue no real credentials outside an isolated, cost-bounded test.

Host loss has the same problem. A delayed departure event cannot guarantee silence. Require provider-enforced suspension on host loss and on reconnect pending admission. Test with the control channel unavailable. If unsupported, stop at the simulated demo and return for an architecture decision. Do not silently relax FR-005, FR-009, FR-011, FR-013, FR-014 or FR-019.

## Alternatives considered

External meeting links give recipients a transferable route outside the school's checks. Operating our own media servers adds relay, deployment and availability work. The existing 031 conversations filter excludes students and its rooms outlive lessons. Reuse its opaque refresh signals only. The 039 family notice path addresses a full group, so 052 needs its own recipient query.

No recording, playback, transcription or storage service. Before real pupil use, document the provider's metadata retention, processing locations, sub-processors, deletion process, school authorisation and applicable transfer decision. Use fictional participants until these checks pass.
