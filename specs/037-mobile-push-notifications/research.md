# Research: Mobile Push

## Delivery providers

**Decision**: Keep FCM for Android and direct APNs for iPhone behind the existing push port. Firebase states Cloud Messaging is free; the existing constitution already provides for the annual Apple Developer membership. FCM/APNs acceptance is not evidence that a person received or read a notification. Apple may coalesce offline notifications.

**Alternatives**: OneSignal adds a provider and imposes a free-plan limit of 1,000 monthly active users for mobile push; it pauses mobile push above the limit, making it a poor fit for the free-only principle. A paid delivery service would require a recorded cost decision. Sources: [Firebase](https://firebase.google.com/products/cloud-messaging), [OneSignal pricing](https://onesignal.com/pricing), [OneSignal limit](https://onesignal.com/blog/whats-changing-on-onesignals-free-plan/), [Apple delivery](https://developer.apple.com/documentation/usernotifications/setting-up-a-remote-notification-server).

## Permission and lifecycle

**Decision**: Mandatory describes in-product policy, not device control. Ask permission contextually, show denied status and keep destination available. Android 13+ uses runtime notification permission; users can decline it. Refresh registrations and remove confirmed invalid tokens; do not treat every invalid-argument error as an invalid token. Sources: [Android permission](https://developer.android.com/develop/ui/compose/notifications/notification-permission), [FCM token management](https://firebase.google.com/docs/cloud-messaging/manage-tokens).

## Privacy and reliability

**Decision**: Generic payload and authenticated recheck, bounded queue, transactional outbox and logical idempotency; coalesce bursts for 15 minutes. A lost response after provider acceptance is ambiguous, so bounded retries can duplicate device notifications even when the logical delivery is unique. Existing permission checks and source records are authoritative. APNs best-effort/coalescing means no delivery or acknowledgement guarantee. Alternatives: detailed payloads leak data on lock screens; synchronous fan-out conflicts with Worker limits.

## New Firebase staging project

**Decision**: The owner chose a new project for staging. The Firebase documentation describes creating the Google project, enabling Firebase and registering Android through Terraform-compatible configuration. Use the same infrastructure-as-code workflow and separate credentials and state already required by the constitution. Project creation needs an authorised Google identity; no billing plan upgrade is assumed. The credential bootstrap must avoid putting private key material in state. See [Firebase infrastructure codelab](https://firebase.google.com/codelabs/firebase-terraform) and [Google project creation](https://docs.cloud.google.com/resource-manager/docs/creating-managing-projects).
