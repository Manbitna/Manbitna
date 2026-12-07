# Data model: 017 Native iPhone app

The iPhone app adds **no school data**. Every school record, permission and audit entry is the one
specified in 001–016. This file lists the one server-side change and the records the app keeps on
the phone.

## Server

### DeviceRegistration (`inbox_devices`, gains the `apns` kind)

Table `inbox_devices` (migration `0055_inbox_dispatch.sql`, feature 005).

| Change | Rule |
|---|---|
| `kind`: CHECK becomes `('fcm', 'web_push', 'apns', 'demo')` | New migration in the range given to the build session (`docs/SESSIONS.md`). No new column, table or SQL function, so no `APP_CALLABLE_FUNCTIONS` change and no demo template rows. |
| `destination` for `apns` | The APNs device token as lowercase hex, 64 to 200 characters (`[0-9a-f]`). Validated in `crates/app/src/inbox/delivery.rs` (`valid_apns_token`, beside `valid_fcm_token`). |
| `p256dh`, `auth_key` | NULL, as for `fcm` (existing CHECK). |
| Lifecycle | Unchanged: tied to the auth session (`ON DELETE CASCADE`), revoked at sign-out, on `DESTINATION_EXPIRED`, and when the membership ends. |

Tenant isolation, relationship checks and the demo rule (`kind = 'demo'` never sends) are the 005
rules; tests extend them to the new kind.

## On the phone

Two scopes, as on Android:

- **Owner** = (account, school, membership, role): offline register work and the verified context.
  It survives a session expiring, so the same account can resume after signing in again
  (`auth/OfflineIdentity.kt`).
- **Session scope** = (session digest, school, membership, role): navigation, form drafts and
  notice drafts. A new session or another account never loads them.

Nothing stored under one owner or scope is ever read under another.

### Session (Keychain)

| Field | Notes |
|---|---|
| `token` | Opaque bearer token from 001. Keychain, `AfterFirstUnlockThisDeviceOnly`. |
| `expiresAt` | From the sign-in response. |
| `accountId` | Owner key for offline work; no profile data. |

Removed at sign-out, sign-out everywhere, a `401`, expiry, and on the first launch after a reinstall.

### VerifiedContext (file, per owner)

| Field | Notes |
|---|---|
| `accountId`, `schoolId`, `membershipId`, `role`, `permissions` | As last confirmed by the school. |
| `school` | Name, logo reference, palette, style, digits, date preference, timezone, language, the school's own office phone number (`contact_phone`, never a person's) and weekend days (`weekend_days`, ISO weekdays). Both are optional: a snapshot saved by an earlier app version has neither, and the app then shows no "call the school" action and shades no rest day until the school confirms the context again. |
| `personName`, `formOfAddress` | The name the school holds for the membership and its form of address (`f`/`m`, 012 FR-019), so headers and greetings name the person offline. Optional for the same reason. |
| `verifiedAt` | Usable offline for 72 hours after this, never beyond what the school confirmed (Android `VerifiedIdentity`). |
| `homeSnapshot` | The role home as last loaded (identifiers, times, counts), so the home renders before the network answers. |

Replaced whenever the school confirms the context again; deleted at explicit sign-out and when the
membership is reported ended.

### OfflineRegister (file, per owner and register)

`Application Support/offline/<account>/<school>/<membership>/<register>.json`, file protection
`completeUntilFirstUserAuthentication`, excluded from backup, rewritten atomically on every change.

| Field | Notes |
|---|---|
| `sessionId`, `date` | The register. |
| `roster` | Pupils (identifier, name, order) as last fetched; **roster clock**: deleted 72 hours after `date`, at explicit sign-out and when the membership ends. |
| `marks` | Current mark per pupil on this phone. |
| `sealedBatches[]` | `{batchId (UUIDv7), ops[{opId, studentId, mark?, markedAt}], submit?{studentIds}, attempts, state}`; never changed after sealing (004 R3). |
| `openBatch` | Taps not yet sealed. |
| `state` | `savedLocal` → `sending` → `receivedDraft` / `acceptedFinal` (015 FR-024), or `needsSignIn`. |
| `oldestUnsentAt` | **Unsent clock**: older than 72 hours, or under an ended membership, the screen asks to send or discard; never purged silently (004 R4). |

Transitions follow 004 R3 and 015 FR-025: an open batch is sealed on its first send attempt; a
sealed batch is removed only after the server's receipt for its `batchId`; an uncertain response
keeps it and retries the same body; a `401` moves it to `needsSignIn` until the same account signs in
again. The file is deleted once it holds no unsent work and its roster clock has run out.

### NoticeDraft (encrypted file, per session scope)

Fields `content`, `noticeId`, `revision`, `dirty`, `savedAt`, ported from `android/.../inbox/DraftRecovery.kt`
(`DraftEdit`): encrypted with a key held in the Keychain, scoped to the session scope, expires 24
hours after `savedAt` (005).

### PushRegistration (`UserDefaults`, per session scope)

| Field | Notes |
|---|---|
| `registrationId` | Returned by `POST /api/v1/m/{membershipId}/inbox/devices`. |
| `tokenHash` | SHA-256 of the APNs token, to notice a changed token. The token itself is not stored. |
| `registeredAt` | Re-register when older than a day (server keeps 30 days), when the token changes, or after a failure. |

### NavigationSnapshot (`SceneStorage`, per session scope)

Fields `scope` (session digest, school, membership, role) and `stack`: the `SchoolRoute` stack (page plus identifier or ISO-date arguments only, never names, phone numbers
or drafts). Restored only when the scope matches and the stack validates (R14); losing it costs only
the position.

### Preferences (`UserDefaults`)

Fields `installMarker`, `lastContext`, `appearance`. Install marker (for the Keychain wipe), last chosen school and membership, appearance (light, dark,
system) as on Android (`account/AppearanceSetting.kt`). No personal data.
