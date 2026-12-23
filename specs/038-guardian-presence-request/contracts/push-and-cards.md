# Push events, deep links and card types: 038

Registered with the foundation; 038 adds no category, channel or card layout of its own.

## Push events (037 inventory rows for 038; spec FR-028)

| Event key | Trigger | Recipients | Category | Body (037) |
|---|---|---|---|---|
| `presence.urgent.sent` | urgent request sent, or office reminder while unanswered | saved recipients still linked | «طلبات الحضور العاجلة» (mandatory, 037 FR-015) | «طلب عاجل: نرجو حضوركم إلى {اسم المدرسة}» (037 FR-017) |
| `presence.urgent.escalated` | delay passed with no answer, or «اتصلوا بي» | urgent owner, then backup; replaced by an administrator, then the director, when not a request handler (FR-027) | «طلبات الحضور العاجلة» | «طلب حضور عاجل يحتاج متابعتك.» (037 FR-017) |
| `presence.urgent.cancelled` | office cancels an urgent request | saved recipients still linked | «طلبات الحضور العاجلة» | «أُلغي الطلب العاجل، لا حاجة للحضور.» (037 FR-017) |
| `presence.non_urgent.sent` | non-urgent sent, or reminder while unanswered | saved recipients still linked | school notices (optional, 037 FR-018) | «لديك تنبيه جديد من {اسم المدرسة}.» |

Payload: school name, body key, opaque reference only (037 FR-005). Presentation: iPhone
`time-sensitive`, Android channel «طلبات الحضور العاجلة» (037 FR-016). Demo: every event goes to the
visitor's demo mailbox (FR-041). Idempotency key: `(request_id, event key, level or reminder n)`.

## Quick replies (FR-031)

| Action id | Label | Requires unlock | Records |
|---|---|---|---|
| `presence.coming` | «أنا قادم/ة» (gendered) | yes | `coming`, `eta_min = null`, `source = lock_screen` |
| `presence.call_me` | «اتصلوا بي» | yes | `call_me`, escalates at once |
| (tap) | open | — | opens the request detail |

Only on `presence.urgent.sent` to guardians. Android below API 31: no actions, tap opens.

## Deep link

`/presence/{rid}` under the membership context; opens the detail after sign-in and re-authorisation,
never «الرسائل» (005 FR-034, 037 FR-021). Ended access shows the safe unavailable state (037 FR-005).

## Office card types («يحتاج انتباهك», spec FR-046)

| Card type | Order | Visible to | Leaves when |
|---|---|---|---|
| `presence_escalated` | first among urgent (027 FR-030) | request handlers | call logged or request closed |
| `presence_urgent` | urgent, after escalated | request handlers | all pupils handed over or cancelled |
| `presence_follow_up` | newest first with other cards | request handlers | answered, cancelled or closed |

No card shows the reason.

## Guardian Home card (005 FR-033)

Item type `presence_request`: open urgent first (005 FR-033 order). Urgent card stays until
hand-over or cancellation; non-urgent until answered, cancelled, closed or past reply-by (FR-018).

## Payload keys added by 038 (as built)

- FCM data and the APNs body carry `event` (the 037 inventory code) whenever the alert names one.
- `urgent_request_sent` and `urgent_request_reminded` also carry `apnsCategory: "PRESENCE_URGENT"`, which the
  Worker turns into APNs `aps.category`; the iPhone registers that category with authentication-required
  actions `presence.coming` and `presence.call_me`. Android shows the same two actions for those events only.
- Escalation pushes are staff alerts of the foundation carrier (no notice): the link endpoint answers
  `{"membershipId", "staffAlert": {"route": "presence_request", "id": requestId}}`; the web and both apps
  open office tracking.
