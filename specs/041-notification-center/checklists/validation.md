# Feature 041 validation

## Local checks

| Surface | Evidence |
| --- | --- |
| Android | `:app:compileDebugKotlin` passed with the generated 041 and Home clients. |
| iPhone | The app build and `ios/ManbitnaAPI/sync-contracts.sh --check` passed. |
| Native parity | `tokens parity` passed, including the direction center and Home row (N01). |
| Web assets | `tokens budget` passed. The director Home was 27.8 KB gzip, the center and preferences were 26.5 KB each, and every measured product page fit its 30 KB cap. The onboarding offer waits for the next eligible page when the user enters through a focused editing workflow. |
| Browser and provider adapters | 19 Node tests passed across onboarding, Web Push and the existing native adapters. These tests use fixtures. |
| Desktop and phone browsers | All 10 Chromium checks passed. They covered email sign-in, a simulated permission dialog after Enable, tab resume, Later, teacher preference access, the desktop rail, and More at 320 CSS pixels with the original bottom tabs. |
| PostgreSQL access | Nine targeted checks passed, covering school and membership isolation, append-only reads, command replay, suggestion badge exclusions, preference isolation, demo-template coverage and urgent-link expiry on handoff to the backup. |
| Director MCP | The center's list and both read tools passed against local PostgreSQL. Replaying a read wrote one audit record, and suggestion body text never appeared in the feed. |
| Demo and privacy | All 12 demo mailbox checks and the request log privacy test passed. The stale staff alert returned a safe 404 in the browser. |

## Staging prerequisites (T002)

The existing deploy workflow supplies the staging environment's three Web Push inputs. The setting names are `INBOX_VAPID_JWK`, `INBOX_VAPID_PUBLIC_KEY` and `INBOX_VAPID_SUBJECT`. Staging still needs confirmation that all three are present and match, the school origin is on HTTPS, and queue and scheduled recovery work. Confirm these through the existing deployment and fictional staging fixtures. [Deployment workflow](../../../.github/workflows/deploy.yml) · [School inbox delivery](../../../infra/README.md#school-inbox-delivery)

## Open rollout checks

- [ ] Complete the full API, access, demo, MCP, log privacy and native test matrix in the [quickstart](../quickstart.md).
- [ ] Measure query plans, p95 Worker CPU, database round trips, Worker subrequests and Home usability at representative pilot volume.
- [ ] Test closed-site delivery on Android, an installed iPhone web app and desktop. Exercise install guidance, permission recovery, cross-origin isolation, stale links, device and membership revocation, and queue recovery.
- [ ] In a desktop Chrome profile, opt in from a tab and reopen the same school in its installed web app. Verify one notification per event and a safe click destination. Record whether each test platform opens the installed window or a tab.
- [ ] Review the RTL layouts, focus order, large text, narrow screen and timed director workflow with Arabic-speaking school staff using fictional accounts.
- [ ] Record the existing privacy and real-data rollout approvals before using pilot data.
