# Contract: device registration, APNs delivery and universal links

## 1. Device registration (amends `specs/005-school-inbox/contracts/openapi.yaml`)

`POST /api/v1/m/{membershipId}/inbox/devices` gains a fourth `oneOf` variant. The 005 contract is
edited in place (contract first), then the server, then the generated clients.

```yaml
- type: object
  required: [kind, token]
  properties:
    kind: { const: apns }
    token: { type: string, pattern: "^[0-9a-f]{64,200}$" }
  additionalProperties: false
```

Responses, the `DELETE .../devices/{registrationId}` call, idempotency on the active
`(school, membership, kind, destination)` and every refusal are unchanged from 005. A demo server
accepts only `demo`, as it already refuses `fcm`.

## 2. APNs delivery (amends `specs/005-school-inbox/contracts/delivery.md`)

| Item | Value |
|---|---|
| Endpoint | `POST https://{INBOX_APNS_HOST}/3/device/{token}`; host `api.sandbox.push.apple.com` (staging) or `api.push.apple.com` (production) |
| Auth | `authorization: bearer <ES256 JWT {iss: TEAM_ID, iat}>`, header `kid: KEY_ID`; cached ≤ 50 min |
| Headers | `apns-topic: INBOX_APNS_TOPIC`, `apns-push-type: alert`, `apns-priority: 10`, `apns-expiration: now + ttl_seconds`, `apns-collapse-id: dispatch_id` |
| Body | `{"aps":{"alert":{"title":<PushAlert.title>,"body":<PushAlert.prompt>},"sound":"default"},"path":<PushAlert.path>}` |
| Success | `200` |
| Expired destination | `410`, or `400` with reason `BadDeviceToken` or `DeviceTokenNotForTopic` → `DESTINATION_EXPIRED` (registration revoked) |
| Provider token | `403` with `ExpiredProviderToken` or `InvalidProviderToken` → drop the cached JWT, sign a new one, retry once in the same attempt |
| Retry | `429`, `5xx`, network errors → the existing dispatch retry with lease and backoff; dropped after `ttl_seconds` |
| Other `4xx` | Permanent failure recorded on the dispatch; not retried |

The body never contains a name, pupil, amount or message text (005 FR-010). When the settings are
missing, APNs dispatches fail as "not configured", like FCM.

## 3. Universal links

`GET /.well-known/apple-app-site-association` on every host the Worker serves (apex, `staging`,
school hosts), `content-type: application/json`, no redirect. On school hosts this exact path is
added to the public list in `crates/app/src/school_host.rs`; nothing else under `/.well-known/`
becomes public there.

```json
{
  "applinks": {
    "details": [
      {
        "appIDs": ["<each IOS_APP_IDS entry>"],
        "components": [
          { "/": "/i/*" },
          { "/": "/inbox/open/*" }
        ]
      }
    ]
  }
}
```

`IOS_APP_IDS` unset or empty → `{"applinks":{"details":[]}}`, so no placeholder is ever published
(same rule as `assetlinks.json`). App entitlement:
`applinks:manbitna.com`, `applinks:staging.manbitna.com`, `applinks:*.manbitna.com`.

On receiving a link the app resolves the school from the host (014), asks for sign-in if needed,
switches context explicitly (spec edge case), re-checks access through the API, and otherwise hands
the URL to Safari. Opening an invitation link never consumes it (014 US1-2).
