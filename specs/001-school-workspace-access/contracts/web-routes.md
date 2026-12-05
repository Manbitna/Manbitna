# Web routes contract: 001 School workspace, sign-in and role-based access

Server-rendered pages served by the Rust Worker (Askama + htmx). This is the web counterpart of
[openapi.yaml](openapi.yaml): the URLs, what each page shows, who may open it, and the
conventions every page follows.

## Conventions (all pages)

- **Document**:
  - `<html lang="ar" dir="rtl">`; `lang`/`dir` follow the person's language when it isn't
    Arabic.
  - The header shows the school logo, the school name and the active role (FR-013).
  - The provider endorsement "منبتنا" sits in the footer (FR-004).
- **Context in the URL**: `/s/{slug}/{role}/…`. The server checks on every request that the
  session's account holds an active membership with that role in that school. Otherwise it
  returns **403**, an Arabic page with no data from the requested page (FR-012).
  On a [school subdomain](../../014-school-subdomains/contracts/web-routes.md), the slug must also
  match the hostname. A mismatched school path is not found, even for a member of both schools.
- **Forms**:
  - Plain HTML forms that work without JavaScript.
  - htmx enhances them with `hx-post` / `hx-target`.
  - A request with the `HX-Request` header receives only the fragment; a normal request
    receives the full page.
- **Unsafe methods** (POST/PUT/PATCH/DELETE) are refused unless `Origin` or `Sec-Fetch-Site`
  is same-origin.
- **Session cookie**: `__Host-mb_session`, `HttpOnly; Secure; SameSite=Lax; Path=/`.
- **Response headers**:
  - `Content-Security-Policy: default-src 'self'; script-src 'self' 'nonce-{n}'; style-src 'self' 'nonce-{n}'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'`,
    where `{n}` is a fresh 16-byte base64url nonce per request. The nonce on `style-src` is for the
    one inline `<style>` of the base layout (the two `@font-face` rules); the nonce on `script-src`
    is for the speculation-rules block. There are no inline style attributes and no inline event
    handlers, and no `'unsafe-inline'` anywhere. The source of truth is
    `app::http::content_security_policy`;
  - `Referrer-Policy: same-origin`;
  - `X-Request-Id`.
- **Speed**:
  - at most 30 KB of compressed JS (htmx and islands);
  - a speculation-rules block prefetches same-origin links on hover or touch;
  - static files are served from `/static/…` with immutable caching.
- **Errors**: Arabic pages for 403, 404, 410 (invitation unavailable) and 429 (too many code
  requests), each with a "contact the school office" hint where relevant.

## Public pages

| Method & path | Purpose | Notes |
|---|---|---|
| `GET /` | Main site: go to sign-in. School subdomain: go to local sign-in or, with a session, local role selection. | The demo keeps its own entrance. |
| `GET /sign-in` | Email form | |
| `POST /sign-in` | Request a one-time code, including Resend from the code screen | Same response for any email; rate-limited; redirects to `/sign-in/code`. A resend (`resend=1`) returns neutral feedback and a retry interval without asking for the address again. |
| `GET /sign-in/code` | 6-digit code form | Accepts Arabic-Indic digits |
| `POST /sign-in/code` | Verify the code | Success: sets the cookie, then redirects to `/choose` (several memberships) or the single home |
| `GET /i/{token}` | Invitation landing | Shows the school, role and invited name; asks to confirm. Expired/used/revoked → 410 page |
| `POST /i/{token}` | Accept the invitation | Sets the cookie, then redirects to the role home |
| `GET /.well-known/assetlinks.json` | Android App Links verification | Static |

## Signed-in, any context

| Method & path | Purpose |
|---|---|
| `GET /choose` | Context switcher: every active membership on the main site, or the roles at this school on its subdomain (FR-014, 014 FR-002) |
| `GET /account` | Email, language and appearance preferences, active sessions (device, last seen) |
| `POST /account/preferences` | Save the language preference and appearance (`system`, `light`, `dark`; 009 FR-019); same rules as `PATCH /me` |
| `GET`/`POST /account/sign-out` | `GET` shows a confirmation (the context switcher links to it); `POST` ends this session only (`app.sign_out`) and clears the cookie |
| `POST /account/sign-out-all` | End all sessions (FR-010) |

## Role homes (FR-012)

Each home lists the sections defined for its role. In 001 every section renders with its Arabic
empty state; features 002–007 fill them.

| Path | Role | Sections (in order) |
|---|---|---|
| `GET /s/{slug}/director/` | Director | Today's groups · uncovered sessions · missing registers · notices · authorised balances |
| `GET /s/{slug}/administrator/` | Administrator | Enrolment queue · timetable · cover desk · registers due · office inbox |
| `GET /s/{slug}/teacher/` | Teacher | Next session (group, time, room) · registers due · notices · cover desk (only for the designated cover coordinator, feature 004) |
| `GET /s/{slug}/student/` | Student | Today's classes · class notices · my published attendance |
| `GET /s/{slug}/guardian/` | Guardian | Child chooser (linked children only, FR-015) |
| `GET /s/{slug}/guardian/child/{studentId}` | Guardian | The child's profile (feature 002's profile partial), attendance, notices and (payer) statement; 403 if not linked |
| `GET /s/{slug}/finance_officer/` | Finance officer | Due instalments · receipts · open pay records (each hidden without its grant) |

## Navigation (FR-012)

Every signed-in page (the role homes, administration, students, staff, groups, timetable, calendar,
the teacher, student and family pages, the sensitive areas) shows the same navigation for the
active membership, built from one list (`app::nav`): the side navigation from 600 px at the start
edge, and the bottom tab bar on phones. Both are server-rendered and work without JavaScript. The
page being shown is marked `aria-current="page"`. The phone bar has at most 5 entries; with more,
the fifth is "المزيد" and opens a sheet that lists the rest.

An entry exists only when the access policy lets the membership open that page (the same `Action`
the page checks), and only for a page that exists:

| Role | Entries, in order |
|---|---|
| Director, administrator | home · students · staff · groups · timetable · calendar · tuition and teacher pay (with their grants) · people and school settings (with `manage_roles`) |
| Teacher | home · my details (`/me`) · my groups |
| Guardian | home · one entry per linked child |
| Student | home · my details (`/profile`) |
| Finance officer | home · students and tuition (with `tuition`) · teacher pay (with `salary_visibility`) |

A role with only a home (a finance officer with no grant) has no navigation. Contact visibility
never hides an entry: the staff page opens without it and hides the numbers itself.

## School administration (director, or administrator with `manage_roles`)

Every function below also exists in the Android app via `openapi.yaml` `/m/{membershipId}/admin/*`
(FR-025, constitution v1.3.0 parity). Both call the same server rules.

| Method & path | Purpose | Spec |
|---|---|---|
| `GET /s/{slug}/{role}/admin/settings` | Identity (name, logo, palette and typeface chosen from the catalog, contacts), calendar basics, digits, month names, calendar display, languages, attendance mode | FR-003–FR-005 |
| `POST /s/{slug}/{role}/admin/settings` | Save; a palette or typeface outside the catalog is refused; audited | FR-003, FR-020 |
| `POST /s/{slug}/{role}/admin/settings/logo` | Upload a logo (≤ 512 KB; PNG/SVG/WebP) to R2 | FR-004 |
| `GET /s/{slug}/{role}/admin/campuses` · `POST …` | List and add campuses. Archiving posts a required reason (3–500 trimmed characters) to `…/{id}/archive` after naming the campus and confirming; history is retained. | FR-002, 015 FR-022 |
| `GET /s/{slug}/{role}/admin/people` | People with roles, status and grants; Arabic search | FR-011, FR-017 |
| `POST /s/{slug}/{role}/admin/people` | Create a person (name, optional Latin name, email) | FR-006 |
| `POST /s/{slug}/{role}/admin/people/{personId}/email` | Add, correct or remove a person's email before inviting them | FR-008, FR-009 |
| `POST /s/{slug}/{role}/admin/invitations` | Invite a person with a role, initial grants and, optionally, a membership window (`starts_on`, `ends_on` exclusive; feature 004's external substitutes); queued when the email quota is used | FR-006, FR-007 |
| `POST /s/{slug}/{role}/admin/invitations/{id}/revoke` · `/resend` | Revoke, or send a new link (the old one stops working) | FR-007 |
| `POST /s/{slug}/{role}/admin/memberships/{id}/end` | End a role with a reason and, optionally, an `ends_on` date (default today; never later than today, never before the role began); refused with 409 and the Arabic explanation if it would leave no `manage_roles` holder | FR-018, FR-019 |
| `POST /s/{slug}/{role}/admin/memberships/{id}/end-sessions` | End all sessions of that person in this school | FR-010 |
| `POST /s/{slug}/{role}/admin/grants` · `/grants/{id}/revoke` | Grant or revoke sensitive permissions, with a reason | FR-017 |
| `GET /s/{slug}/{role}/admin/grants` | The school's grants (holder, permission, reason, who, until when, state) with the grant form and a revoke dialog; the director, or an administrator with `manage_roles` | FR-017 |
| `GET /s/{slug}/{role}/admin/audit` | Audit trail: filters by person, action and date | FR-020 |
| `GET /s/{slug}/{role}/admin/support` · `POST …` · `POST …/{id}/revoke` | Time-limited support grants for platform operators | FR-022 |

`{role}` here is the admin's own active role (`director` or `administrator`), keeping the
context explicit.

## Platform operator console

| Method & path | Purpose | Spec |
|---|---|---|
| `GET /ops/` | Schools: setup status, subscription status, support requests, service status. No school records. | FR-021 |
| `GET /ops/schools/{schoolId}` | School metadata. Records visible only under an active support grant; every request audited in that school | FR-022 |
| `GET /ops/schools/{schoolId}/people` | Under an active support grant: 50 people per page (`?offset=`), visible range and total, names and roles only. Every page rechecks the grant and records one `support.access` event; 403 without the grant. | FR-022, 015 FR-020 |
| `GET /ops/usage` | Free-tier figures against their daily limits; alert at 70% | FR-021, research R14 |
| `POST /ops/sign-out` | Ends the operator's session | |

## Sensitive areas (US6)

| Method & path | Purpose | Spec |
|---|---|---|
| `GET /s/{slug}/{role}/finance/tuition` | The tuition area: opens only with `tuition` (director, administrator, finance officer); features 006 fills it | FR-017 |
| `GET /s/{slug}/{role}/finance/pay` | The teacher pay area: opens only with `salary_visibility`; feature 007 fills it | FR-017 |

The homes of those roles link only the areas their grants open.

## htmx fragments

| Fragment | Trigger | Returns |
|---|---|---|
| `GET /s/{slug}/{role}/admin/people?q=` | Typing in the search box (`hx-trigger="input changed delay:250ms"`) | Table body rows |
| `POST /s/{slug}/{role}/admin/settings` | Settings form | The form, with saved notice or Arabic validation errors |
| `POST /s/{slug}/{role}/admin/memberships/{id}/end` | Confirm dialog | The updated person row |
