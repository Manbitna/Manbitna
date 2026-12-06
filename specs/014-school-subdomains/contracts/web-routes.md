# Web host contract

| Host / request | Result |
|---|---|
| `manbitna.com` | Existing routes, sessions, invitations, operator console and Android API. |
| Known school, `GET /` | Signed out: local sign-in. Signed in: local role home or chooser. |
| School, `/{role}/…` | Canonical role path. The host identifies the school and the normal membership and relationship checks still apply. |
| School, `GET` or `HEAD /s/{slug}` | A matching slug redirects to the school root. |
| School, legacy `/s/{slug}/{role}/…` | GET and HEAD return 308 to the short path with the query intact. Existing write requests reach the same role handler. Paths naming a different school return 404. |
| School, sign-in or `/choose` | One local role goes straight home; several require a choice. No local role grants no school access. |
| School, `/i/{token}`, `/inbox/open/{locator}`, `/logos/{key}` | Only that school's invitation, notice or public logo. A wrong-host invitation is unavailable and remains unused. |
| School, `/ops`, `/api`, demo-only or unknown routes | Not found. No redirect to another tenant. |
| Unknown/closed school root | Not found; database failure is an error, not a false “not found”. |
| Demo, staging, mail | Never routed to the production school application. |

A school switch is an explicit link to the other school's origin, not a session transfer.
Sign-out on this device applies to the current session; the existing explicit sign-out-everywhere
action still applies account-wide.

The Android context endpoint stays on the apex. Its existing `office_web_url` field uses the
canonical web home for the configured environment.
