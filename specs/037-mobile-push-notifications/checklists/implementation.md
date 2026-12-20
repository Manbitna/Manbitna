# Implementation Investigation: Mobile Push

## T001 · Existing delivery ownership

- Feature 004 writes attendance and cover events to `attendance_outbox`; `crates/app/src/inbox/attendance.rs` and `crates/db/src/inbox/attendance.rs` project them into inbox notices and alert intents. Keep this as the single producer of these inbox alerts; category classification must not enqueue a second notification for the same source event.
- Feature 005 owns notice intents and dispatch in `crates/db/src/inbox/dispatch.rs` and `crates/app/src/inbox/delivery.rs`. Its worker fans out in batches of three, rechecks scope, claims dispatches, recovers pending work, retires invalid targets and refuses real senders in demo. Extend that pipeline and preserve existing email fallback rather than running a parallel notice sender.
- Feature 031 owns a separate transactional outbox in `crates/db/src/conversations/outbox.rs`, inserted by `crates/db/src/conversations/posts.rs` and swept by `crates/app/src/conversations/delivery.rs`. It already creates push rows and excludes muted memberships. Apply 037 preferences in this existing path and avoid adding a second conversation event producer.
- Features 029 and 030 store progress and suggestion records in `crates/db/src/progress/` and `crates/db/src/suggestions.rs`; they need new notification event producers. Commit their events with source writes, preserve access and content boundaries, and use one logical delivery per destination.
- Android has membership registration and permission handling in `android/app/src/main/java/com/manbitna/app/inbox/PushRegistrations.kt`; iPhone has the corresponding APNs registration in `ios/Manbitna/Inbox/PushRegistrations.swift`. Reuse the link gates and registration lifecycle rather than starting separate device lists.
- Both real transports already exist in `crates/worker/src/push.rs` and `crates/worker/src/push.js`. The demo port is `crates/app/src/demo/inbox_delivery.rs`; preserve demo-only routing and add coverage for every new event.

## T002 · APNs transport investigation (not complete)

Apple requires HTTP/2 and TLS 1.2 or newer for APNs: [Apple APNs connection documentation](https://developer.apple.com/documentation/usernotifications/establishing-a-connection-to-apns). The existing Worker adapter sends via `fetch` to the APNs endpoint, but source inspection does not prove which protocol is negotiated in deployed staging or that a signed iPhone receives the notification. Existing 017 task T046 explicitly requires the staging APNs spike and stops push tasks if HTTP/2 is unavailable. The staging spike and physical-device check have not been performed in this workspace; no success or failure is inferred. Firebase and Apple configuration, secrets and manual account exceptions are documented in `infra/README.md`. FCM and APNs provider setup and free-tier/queue measurements remain to be verified in the target environment.

## T003 · Source specification alignment

005 FR-010/026/028 now apply category policy while retaining email fallback only for no active destination. 017 SC-005 excludes suppressed notifications and treats delivery as a trial target. 029 permits the explicit progress events in 037; 030 permits generic content-free suggestion pushes. 037 defines current notice version classification, logical idempotency and best-effort delivery. Recheck these boundaries when integrating producers.

Android-focused implementation proceeds while T002 APNs staging validation remains deferred by the owner; iPhone parity and validation remain required before release.
