# Feature Specification: Observability for the server and the apps

**Feature branch** `claude/zen-carson-958582` · **Created** 2026-12-17 · **Status** Draft

**Input** Install full observability: the server logs every useful fact at every useful step, and the Android and iPhone apps report crashes and errors to a free monitoring tool.

## User Scenarios & Testing

### User Story 1 - Find out why one request failed (Priority P1)

A support person (the owner during the pilot) gets a report that a page or action failed for a school. Today they can search by the request ID on an error page and see only stalled database operations. They need the whole path of that request.

**Why this priority** Every other story depends on being able to follow one request end to end.

**Independent test** Trigger a failing request on staging, take the request ID from the error page, search the logs and read the request from arrival to response.

1. Given any API or web request, when it finishes, the logs hold one summary entry with request ID, school, route, status, duration, database query count, subrequest count and outcome.
2. Given a request that is refused by an access check, an invalid input or a downstream failure, when searching by its request ID, the entries name the step that refused or failed and why, without the data involved.
3. Given a request that exceeds its time limit, the existing wait entries and the new summary share the same request ID.

### User Story 2 - See what the server does outside requests (Priority P1)

Queue consumers, scheduled jobs, imports and outbound sends (email, push) run without a user watching. When one fails or retries silently, nobody knows.

**Independent test** Run an import, a scheduled job and an outbound send in the demo build. Force one failure each. Read the logs.

1. Given a background job, when it starts, finishes, retries or gives up, an entry records job kind, school, attempt number, duration and outcome.
2. Given an outbound send, when it succeeds or fails, an entry records channel, school, outcome and provider error class. It never records the address, recipient name or message content.

### User Story 3 - Know when an app crashes or misbehaves (Priority P1)

A teacher's phone app crashes during the morning register. Nobody tells the owner. They need to see crashes, hangs and unexpected errors from both apps, grouped, with the app version and the steps before the failure.

**Independent test** Install a staging build of each app, force a crash and a handled error, and open the monitoring dashboard.

1. Given a crash, a hang or a handled unexpected error on Android or iPhone, when the app next has a connection, one grouped issue appears with app version, device model, OS version and the last screens and actions before it.
2. Given the same fault on both apps, the issues are filterable by platform in one place.
3. Given a new release, the dashboard shows the share of sessions without a crash for that release.

### User Story 4 - Connect an app error to the server (Priority P2)

An app shows an error after a failed call. The owner wants the server's side of the same call.

**Independent test** Force a server error from each app. Copy the request ID from the app issue and find it in the server logs.

1. Given an API call from either app, the server returns the request ID on every response, including errors, and the app attaches it to any error it reports.
2. Given a request ID in an app issue, searching it in the server logs finds the summary entry of that request.

### User Story 5 - Be told when it matters (Priority P2)

The owner does not watch dashboards. A new crash type or a spike must reach them.

**Independent test** Introduce a new crash in a staging build. The owner receives one email.

1. Given a crash type not seen before in a release, one email alert reaches the owner. A repeat does not send another within a day.
2. Given the daily free request ceiling is close, the owner is warned by 001's existing usage thresholds. The log allowance cannot run out before that ceiling does.

### User Story 6 - Review failed web requests (Priority P1)

The owner reviews production failures by time, HTTP status, action and reason, then follows
one failure to its request evidence. A reported failure can be found from its request reference
or from the approximate time and action when the reporter has no reference.

1. Given successful requests and HTTP 400, 404, 429 and 503 responses in the same time range,
   the failure view lists each failed request with its status, route template, reason when
   available, and request ID. The owner can count recurring failures by route, status and reason.
2. Given a Worker exception that prevented an application summary, its failed invocation is
   visible with the runtime outcome and Cloudflare's correlation identifiers when available.
3. If the account supports a scheduled alert on the failure signal, the owner can receive
   a threshold notification and use the same failure view to investigate it.

### User Story 7 - See failures experienced in the browser (Priority P1)

The owner can find a visible web error even when the response was successful, and
diagnose a browser failure even when no response arrived.

1. A page or fragment displays an error banner, or a request displays an error toast.
   The web Sentry project receives a fixed code, screen, and response request ID when known.
   This also works for an error message delivered in a 2xx response.
2. An uncaught exception, unhandled rejection, or web request transport failure occurs.
   The project receives a separately identifiable browser event. Canceling a request
   and hiding a control after a permission check produce no browser failure event.

### Edge Cases

- No connection: the apps queue reports on the phone and send them later. They never block or slow the screen the user is on.
- The monitoring service is down or its free quota is used up: apps and server work normally. Reports are dropped, not retried without limit.
- A demo or development build never sends anything to the monitoring service and never sends real-looking data anywhere. It keeps reports visible locally for demos.
- Logging volume exceeds the daily free allowance: noisy, repeated entries are sampled first. Errors and request summaries are kept.
- A user signs out or switches school: later reports carry no trace of the previous identity or school.
- Logging itself fails: the request still completes normally.

## Requirements

### Functional Requirements

**Server**

- **FR-001** Every HTTP request on the Worker MUST produce exactly one structured summary entry on completion: request ID, school ID, surface (web, API, app), route template (never the path with identifiers), method, status, wall-clock duration, database query count, subrequest count and outcome class (ok, refused, invalid, failed, timed out). CPU time is read from Cloudflare's own invocation record, which a Worker cannot measure for itself.
- **FR-002** The school ID MUST come only from the request context established in 001. Requests with no school context log none.
- **FR-003** Refused access and authority checks MUST be logged with the check and the reason class. Refusals MUST be distinguishable from invalid input and from failures. An allowed request is shown by its summary outcome, not by a separate line. Entries never contain the data being protected.
- **FR-004** Every response, including errors and timeouts, MUST carry the server's request ID. The server always makes its own, because the audit trail stores it. When a client sends a well-formed client request ID, the server MUST log it next to the server ID; a malformed or oversized value is ignored.
- **FR-005** Queue consumers, scheduled jobs and imports MUST log start, completion, retry and final failure with job kind, school, attempt and duration. Each outbound send MUST log channel, school, outcome and error class.
- **FR-006** Entries MUST NOT contain: personal data of any person, pupil or class names, message or suggestion text, email addresses, phone numbers, one-time codes, session tokens, SQL text or bind values, request or response bodies. A test MUST fail the build when a known marker value placed in a request appears in any log entry. The one exception is the refused-request entry of FR-040.
- **FR-007** Log entries MUST use stable field names and levels (error, warn, info, debug). Debug entries are off by default and can be turned on per environment without a code change.
- **FR-008** Logging MUST stay inside the pilot limits: it adds no subrequest and no more than 0.5 ms of CPU to a common request, and total daily volume fits the free logging allowance with common-request traffic at the expected pilot scale. Entries that repeat within a request MUST be collapsed into one entry with a count.
- **FR-009** The demo build MUST keep its own log sink that holds entries locally and sends nothing to an external service, as with the demo mailbox. Cloudflare's own log store, which every deployment already uses, is not external. A test MUST prove no demo build wires the external sink.
- **FR-010** The operator console MUST NOT expose log content to school staff. Support access to logs follows the existing rules for operators: no standing access to school data.

**Apps (Android and iPhone, shipped together, 017 FR-003)**

- **FR-011** Each app MUST report to one free monitoring service: crashes, hangs and not-responding events, and handled unexpected errors, each with app version, build, platform, OS version and device model.
- **FR-012** Each report MUST include the last screens opened and the last user actions and API calls (route template and status only, never the body), up to a bounded number.
- **FR-013** Reports identify the signed-in person only as FR-042 says. Apart from that email address, reports MUST NOT contain names, email addresses, phone numbers, pupil or class names, message or suggestion text, free-text field contents, screenshots, view hierarchies or precise location. Scrubbing runs on the phone before anything is sent, and a test MUST fail the build when a marker value typed into a form is found in any outgoing report.
- **FR-014** Each report of a failed API call MUST include the client request ID the app sent and, when a response arrived, the server request ID from it (FR-004).
- **FR-015** The apps MUST track release health: sessions per release and the share ending without a crash.
- **FR-016** Reporting MUST NOT delay screens, block the main thread or be required for the app to work. The app size increase MUST stay inside the constitution's 15 MB limit and the home screen opening time inside its 2 second limit.
- **FR-017** The monitoring project key MUST be supplied at build time from CI secrets, never committed,
  except the iPhone app's public key, which MAY be committed in its build settings (it ships inside the app
  and only allows sending); iPhone simulator builds, and so test runs, MUST have none. A build with no key reports nothing. Demo builds MUST never have a key, even if one is passed, and other development builds have none unless one is set on purpose for a check, apart from an iPhone
  build installed on a device. A test MUST prove both.
- **FR-018** Users MUST be told in the privacy notice that crash and error data is collected and what it contains, including that it names the signed-in person (FR-042). v1 has no in-app switch; this is revisited with the Law 18-07 review.
- **FR-019** Alerts: a first-seen crash or error type in a release MUST email the owner. Repeats are not re-sent within 24 hours.
- **FR-020** Symbol and mapping files that make crash reports readable MUST be uploaded by CI per release, not by hand.

**Whole feature**

- **FR-021** Everything this feature needs in a provider (monitoring project, alert rules, log settings) MUST be declared as code, or listed in `infra/README.md` with a runbook where no provider can manage it.
- **FR-022** The feature MUST cost nothing on the pilot's free tiers. Reaching a free limit is reported to the owner and is a recorded decision, per the constitution.
- **FR-023** The monitoring service stays behind an adapter on each platform so it can be replaced.

### Evidence gaps found in production (added 2026-12-18)

A production 503 on `POST /api/v1/m/{membershipId}/conversations/preview` could not be explained from the logs: the summary named the route `unmatched`, the revision `unknown`, and the `db_wait` entry gave the failing operation but not the database's own answer. These requirements close those gaps.

- **FR-024** The request summary MUST name the route template of every request, including when the Worker replaced the router's response with a timeout or database-unavailable response. `unmatched` means only that no route matched.
- **FR-025** Every failure caused by the database MUST log its evidence on the `db_wait` entry and on the request summary: the SQLSTATE (five characters, `0-9A-Z`) when Postgres answered with an error, otherwise a fixed fault name (`peer_closed`, `socket_read`, `socket_write`, `connect`). Never the error message, which can quote data. A connection the database side closes in the middle of a request is a transport failure like any other.
- **FR-026** Every deployed Worker MUST log the revision it was built from. The render step takes it from `GIT_REVISION`, and from the checked-out commit when that is unset, so a deploy from a workstation is labelled too.
- **FR-027** Every 5xx response MUST be matched by at least one `error` or `db_wait` entry with the same request ID that names its class, and the evidence of FR-025 when the database was involved.
- **FR-028** `infra/README.md` MUST say how to find one request from its Cloudflare ray ID or `X-Request-ID` with the `cf observability` command, and what each fault name and SQLSTATE class means.

### Temporary exception: database error text (added 2026-12-18)

- **FR-033** Until the unexplained `conversations/preview` 503s are understood, `db_wait` and the 5xx summary MAY carry `pgerr`: every field of the database's error response (`M`, `D`, `H`, `W`, …) as `code=value` pairs, cut to 1 KiB. This overrides FR-006 for database error text only, because the message and its detail can quote data. It MUST be removed, with its test, once the cause is found, or narrowed to the primary message.

### Business steps inside a request (added 2026-12-18)

The summary says how a request ended, not what it did. These entries say what it did, without storing any of the data it touched. They are `debug` entries: off at the default level, on per environment with `log_level = "debug"` and no code change (FR-007). The summary stays the one `info` line per request (FR-001).

- **FR-029** When the level is `debug`, a request MUST log one `ev=step` entry per distinct business step it took, with the request ID, before its summary. Step entries hold fixed words, counts and table names only (FR-006).
- **FR-030** Every policy decision, allowed or denied, MUST be a step `access`: the action name, `allow` or `deny`, the deny reason for a deny, and `n` when the request asked the same question more than once. Not only the first deny, which the summary keeps.
- **FR-031** Every statement that changes data MUST be counted by verb (`insert`, `update`, `delete`) and table, read from the statement template, and logged as a step `write` with the statements run (`stmts`) and the rows the database reported (`rows`). A row lock, an upsert's update branch and a read are not writes. A statement the logger cannot classify is not guessed at and is not logged.
- **FR-032** The steps of one request are bounded: at most 32 distinct policy questions and 16 distinct verb and table pairs. A request over a bound drops the extra ones, never the summary.

### Web failure monitoring

- **FR-034** The owner MUST be able to list retained HTTP responses of 400 and above for a selected deployed environment and time range, including API requests made by the web app. Each application row MUST include the status, UTC time, method, route template, outcome, available reason codes, revision and request ID. A large result MUST be paginated.
- **FR-035** The owner MUST be able to find failed HTTP Worker invocations even when the application did not write a summary. The failure view MUST identify these by runtime outcome and carry the Cloudflare Ray ID or invocation ID when available. It MUST omit raw URLs, headers, error text and school identifiers. The runbook MUST cover grouping HTTP failures and following a reported reference.
- **FR-036** The owner MUST have a runbook for enabling scheduled failure-count email alerts where the existing Cloudflare plan exposes the required dataset. The alert MUST include aggregate counts only. There is no school-facing notification or mobile push for these operator events.

### Browser errors

- **FR-037** The web app MUST report visible error banners and error toasts using a fixed code, safe screen or action, and the server request ID when available. It MUST report feedback returned with 2xx responses and exclude success and informational feedback. These are warnings, not errors; a field message is grouped by its field, whatever the screen.
- **FR-038** Uncaught JavaScript exceptions, unhandled promise rejections, and transport failures of app fetch and htmx requests MUST be distinguishable from visible errors. An intentional abort MUST be ignored. A failed request without a response has no server request ID.
- **FR-039** Browser events MUST go to a dedicated project in the existing Sentry organization. Build events from approved fields only. Exclude DOM text, URL (other than the address of the site's own scripts, FR-044) and referrer, form input, exception messages and raw stacks, identifiers of people or schools other than those of FR-042, and request and response data. The provider MUST scrub IP addresses. No demo or unconfigured build may send events. Delivery MUST be asynchronous, bounded and compatible with the web JavaScript budget. No school-facing push is needed. So a report can be diagnosed, it MUST also carry: for a field message, the field's fixed name (record identifiers replaced) and whether the field was left empty; for a transport failure, the method, the shape of the target path (every segment that is not a fixed word replaced, no query), whether the browser was online and whether the page was visible.
- **FR-040** A request answered 422 MUST also write one `invalid` entry beside its summary, so the owner can see why the input was refused: request ID, school, the signed-in person, membership and role when known, method, route, path, query, headers, the submitted fields or body, and the problem document or the error messages the page showed. Uploaded files appear as name, type and size only. Passwords, one-time codes, tokens (also inside a path), cookies, authorization headers and push subscription keys MUST be replaced before writing. Long values are cut so one entry stays within the log line limit. The body sent to the routes of a family's announced absence, and to the assistant endpoint, is left out whole, because it can hold a health reason (059 FR-013). No other status writes this entry, and capturing MUST NOT change what a handler receives or answers.
- **FR-041** Production, and no other environment, MUST export the Worker's logs and traces over OTLP to the owner's Grafana Cloud, without filtering: this includes the FR-040 entry and request URLs as Cloudflare records them, invitation links too. Cloudflare keeps its own copy. The destinations are declared in code; their endpoint and credential come from CI secrets, and while either is unset nothing is exported.

### Screen replay of web errors (added 2026-12-26)

The trail of FR-043 says what happened before a failure, not what the person saw. Decided by the founder.

- **FR-045** The dedicated 052 voice call page keeps browser error reporting and skips screen replay. On other production pages, while someone is signed in to a school, the web app MUST keep a recording of the current page (at most about the last minute) in memory, and send it only when that page reports an error other than a field message. All text, input values and media are masked on the device before sending; attributes other than layout ones are removed, so no `tel:`, `mailto:`, label or data attribute leaves the page; record identifiers, the school's host and query strings are removed from addresses; replay's own click and network entries are not sent. The recording names the signed-in person as FR-042 says and is linked from its error report. The recorder is Sentry's replay SDK, pinned by version and integrity hash and loaded from Sentry's CDN after the page has loaded; it sends nothing but recordings. A failure to load it changes nothing else. Sessions without an error are never sent. This overrides FR-039 for recordings only. The privacy notice MUST say so (FR-018). The apps record nothing (FR-013).

### Who hit it, and what led there (added 2026-12-25)

A web report said `request_failed` and nothing else, so neither the person nor the path to the failure could be told. Decided by the founder.

- **FR-042** While someone is signed in to a school, every report from the web app and both apps MUST carry their account ID and email address as the report's user, and the membership ID, school ID and role as tags. Nothing else about the person is sent. Signing out or switching school removes them from later reports, with the trail of FR-043.
- **FR-043** A web report MUST carry, like an app report (FR-012), a bounded trail (at most 50 entries) of what came before it in the same tab: screens with their request ID, form submissions, requests with method, path shape and status, and visible error codes. The trail survives page loads and never holds text from the page, field values, queries or identifiers in paths.
- **FR-044** A web report MUST carry what an app report carries about the device (FR-011): browser, operating system, screen and window size, language, time zone, connection and whether it is online. A script failure and a failed `fetch` MUST carry the error's class name and the frames of the site's own scripts (file and its address, function, line, column), and never its message; the build publishes source maps so those frames read as source. An answer of 500 or more to the page's own request MUST be reported as an error with its request ID, as the apps do.

### Key Entities

- **Request ID** a unique value for one request. Created by the client or server, returned on every response, present on every log entry and every app error report about that call.
- **Request summary entry** one per request, with the fields in FR-001.
- **Job entry** one per start, completion, retry or failure of background work.
- **App issue** a grouped crash or error in the monitoring service, with release, platform and breadcrumbs. Its only personal data is that of FR-042.

## Success Criteria

### Measurable Outcomes

- **SC-001** For 20 deliberately failed requests of different kinds, the owner finds the failing step from the request ID alone in under 2 minutes each.
- **SC-002** A forced crash and a forced handled error in each app appear in the monitoring dashboard within 5 minutes of the app next being online, with the release and platform.
- **SC-003** Across all automated and manual runs, zero known marker values appear in server logs or app reports.
- **SC-004** Common requests stay within the existing 5 ms CPU target, and added logging cost is under 0.5 ms per request, measured on staging.
- **SC-005** Over a week of staging traffic, log volume stays under 50% of the daily free allowance.
- **SC-006** From a request ID shown in an app issue, the matching server entry is found in under 1 minute.
- **SC-007** A new crash type triggers exactly one owner email, within 15 minutes.
- **SC-009** With `log_level = "debug"`, a request that marks attendance, saves a student or publishes a timetable shows which policy checks it passed and which tables it changed and by how many rows. At `info` none of this appears and the log volume is unchanged.
- **SC-008** For each server failure forced in tests (a SQL error, a peer-closed connection, a socket error, a failed connect, a deadline, an internal error), the request summary alone names the route and the cause class, and the matching `db_wait` entry names the SQLSTATE or fault.
- **SC-010** A staging 404 and 5xx are distinguishable in the failure view, and their request IDs resolve to the original summaries. A failed runtime invocation is identifiable by its Cloudflare reference. Local tests verify pagination and output redaction.
- **SC-011** A visible error delivered with 2xx, an uncaught script exception and a transport failure produce distinct, correlated events when applicable. A success toast, debug access denial, aborted request and demo page produce none. A marker in page content, exception text and a request URL is absent from the transmitted envelope.

## Assumptions

- The pilot owner is the only reader of logs and the monitoring dashboard.
- Sentry's free Developer plan is the chosen monitoring service (decided by the owner, 2026-12-17). Its limits (about 5k errors a month, one user, short retention) fit the pilot. Passing them is a recorded decision per the constitution.
- Cloudflare Workers Logs, enabled by 001 FR-026, remains the server log store. Its 0.5 GB per day allowance and seven-day retention are accepted. An external log store is out of scope.
- Request IDs already exist (001 FR-026a); this feature extends them to every response, every entry and the apps.
- Out of scope: product analytics, session replay other than FR-045, screenshots, user feedback widgets, a status page, uptime probes, and tracing across the database. The server failure view covers retained Worker telemetry. Browser reporting covers application code and requests observed by the loaded browser reporter. Delivery depends on connectivity and the existing Sentry quota.
- Under Law 18-07, crash data, with the signed-in person's email address (FR-042), sent to a vendor abroad needs the same recorded review as other transfers, before any real school installs the apps.
- Depends on 001 (request context, tenant), 017 (app parity), 010 (demo build) and the infrastructure rules in the constitution.

### Push notification delivery and click telemetry (added 2026-12-30)

- **FR-045** Push `ev=send` entries MUST carry `category`, `event` (when present), `dispatch_id`, `role`, `provider_ms` and `lag_ms` (wall time between `due_at` and claim), and MUST distinguish `destination_expired` (at `warn` level) from `provider_refused`. Skipped push dispatches MUST emit `ev=push_skip` with `school`, `dispatch_id`, `category`, `event` (when present), `role` and `reason`.
- **FR-046** Opening a push locator carrying `?d={dispatch_id}` on `/api/v1/inbox/links/{locator}` or `/inbox/open/{locator}` MUST emit `ev=push_open` with `req`, `school`, `dispatch_id`, `channel`, `category`, `event` (when present), `role`, `resolve_outcome`, `first_open` and `time_to_open_ms` (when `sent_at` is known). No names, tokens, endpoints or message text may appear in any push telemetry entry.
