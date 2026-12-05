# Research: 005 School Inbox, Notices and Parent App

## R1. Identify audiences by school person and role

**Decision.** Use 001's active request membership and 002/003's person and relationship IDs.
An audience row per person and role permits a guardian without an account to be counted and
called. Groups resolve through current enrolments and verified guardian links or enabled
student accounts. All guardians resolve via current verified links. Current active staff
with an account are eligible in each selected staff role. Use the school-local date and the
002 verification stamp on the relationship. Regular teachers have current assigned groups.
A cover teacher may post to precisely the 004 group covered by an active
`cover_announcements` grant. That grant does not permit privately contacting a family.
A teacher starts private contact only through regular current student reach, with a verified link.

**Rationale.** Audience snapshots need to survive later enrolment and account changes. A
join against saved child/link paths checks current access without resolving a fresh audience.
A verified, gapless successor of a saved guardian link preserves the same child path when
002 changes only the relationship's effective-dated flags. Ending it without a verified
successor, or inserting a new link after a gap, does not restore access to the saved path.
School-wide guardian notices retain the same saved link rule, and appear under every currently
authorised child filter once the guardian has at least one surviving saved link. End of one
path hides that path's labels and child while the other valid paths keep the notice visible.
A student's group transfer preserves history for their own saved student, subject to current
student role and an active student record. Current grants also bound sender status reads.
All checks apply to counts, pages, filters, history, alerts and deep links.

**Alternatives considered.** Account-identity deduplication loses guardians without
accounts and merges role contexts. Resolving the audience on each read leaks older notices to
new group members. A session cover by itself does not confer an announcement grant.

## R2. Preview exact audience and preserve notice history

**Decision.** Autosave a revisioned server draft. On web and Android retain one encrypted
pending edit per editor and draft for up to 24 hours, recoverable after the app closes under
the same authenticated session and membership. On web, use Web Crypto and a draft recovery
key derived server-side from the 001 session secret and membership, returned only on the
authenticated compose page. On Android use app-private storage and Android Keystore.
Clear on confirmed save, sign-out or expiry. Keep recovery data separate from OpenAPI and
never cache received notices or thread contents. Give the no-JS form an explicit save action
and show saved/pending state in both clients. Preview returns school, class labels, unique count
and a digest bound to the draft revision, actor context and exact canonical recipient/link/group
rows and visible labels. Publish recomputes under the current transaction and saves that same
set only on a match, including equal-count swaps. Use a single materialized audience query in the
atomic write and a same-scope idempotency receipt. A changed draft or audience returns 409 and
requires a new preview. Successful replays return the original result after authorization.

**Rationale.** Atomic snapshot, audit and dispatch intent can commit within one write even
when a class has no active devices. Store notice revisions and archive history append-only.
Revisions preserve recipient identity, paths and source. Significant corrections are visibly
timestamped and queue a discreet alert. A fresh acknowledgement changes the acknowledgement
epoch only when explicitly selected on a significant correction. Minor corrections preserve
the epoch. Open and acknowledgement receipts are separate events keyed by epoch; an
acknowledgement also records the opening it implies (015 FR-026). For an acknowledgement
require that the requester submitted the currently rendered
revision. A stale correction or edit conflict returns the current resource or a route
to reload it. Pinned notices remain on top through the school-local pin date.

**Alternatives considered.** Comparing counts would miss roster swaps. Updating a sent row in
place would destroy reviewable history. Tracking opens in any GET would count background preview
and link scanning; 015 FR-026 records an opening only in the answer to a real navigation to the
notice page, never for a prefetch, `HEAD`, scripted fetch or link resolution.

## R3. Private participation and urgent follow-up

**Decision.** Key family threads to one child and one verified family or student relationship.
Use one notice reply thread per initiating recipient and child (staff-to-office has no child).
A teacher thread retains its named teacher participant after group reassignment, while school
role, shared scope and the family's child link must still be valid. A teacher-authored private
first contact is an independent thread. An office thread is assigned to its designated default
staff member at creation, or the backup if that primary is unavailable. Current assignees
are participants. A handover ends the prior assignee's access.
Default duties go to the current administrator and director backup, using oldest active
membership then ID where there is more than one, with explicit overrides in settings.
When primary is unavailable the backup may take over via metadata and an audited assignment.
The current designated triager may claim an unassigned thread through the same metadata route.
A director or administrator outside participation opens a thread only after providing a reason
in the same transaction that writes a visible review record and audit event. Review returns
that page of messages only. Further review pages require another reason. The reviewer gains no
reply, contact or standing access. A transport retry may return only the same frozen page
anchor for five minutes after the reviewed event, and only while the same role remains
authorized. A fresh deliberate view logs a new review. Support grants and payer roles
supply no thread access.
Guardians and eligible students reopen a resolved office thread by replying.

**Rationale.** Queue and thread details have different access predicates. Keep the assigned
staff member as the only office participant, with minimal handover metadata for the designated
backup. Define urgent as important plus acknowledgement requested. Designated follow-up staff
may see outstanding status, but dial only through 002's `contact_visibility` and 004's contact
attempts path. Reuse the existing number reference, store purpose and notice ID, and keep the
event separate from acknowledgement. Student reply policy uses age in completed years from the
existing birth date in the school's timezone and is checked on every question or follow-up.

**Alternatives considered.** Making all office staff silent participants would bypass FR-014.
Using contact permission or payer relationship alone would widen data access.

## R4. Use the inbox as the durable record and recheck dispatch rights

**Decision.** Publish, significant correction and reminder commands commit durable alert intents
with their audit or receipt. Fan out using claimable PostgreSQL rows and the existing 004
queue, DLQ and every-tick scheduler. Carry school and work IDs only. Use separate queue
operations for in-app projection and external dispatch. A stable key deduplicates each logical
notice/event and recipient context, and each eligible recipient/target dispatch. Resolve
relationships on both projection and dispatch, then also recheck on reads and link opens.
A reminder targets recipients outstanding in the current epoch when requested. Recheck
outstanding status, notice availability, current role/reach and active channels before each
attempt. Surface the latest applicable reminder on the original inbox item while it is still
outstanding, even without an external target. A reminder for an old epoch is skipped.
Use one retryable send per claimed target,
short leases, bounded retries and recovery by sweep. Use operational counts with no recipient
identifiers in logs.

**Rationale.** The queue delivers at least once and messages can be reordered, delayed or
expire. Claim leases and retry keys prevent duplicates in the database, and persistent work
survives broker and provider failures. Replayed jobs must not create new inbox copies or
mailbox rows. Reduce visible duplicate push on retries using stable notification IDs/tags.
A crash after external provider acceptance can still repeat a push. Provider acceptance,
viewing and acknowledgement are separate facts.

**Alternatives considered.** Inline fan-out can outlive a request or lose delivery. Queue-only
state cannot prevent replay and cannot recover work lost on broker retention. Cloudflare's
[queue guarantees](https://developers.cloudflare.com/queues/reference/delivery-guarantees/),
[pricing](https://developers.cloudflare.com/queues/platform/pricing/) and
[Workers limits](https://developers.cloudflare.com/workers/platform/limits/) guide the caps.

## R5. Adopt the feature 004 handoff

**Decision.** Reuse the original event envelope and six kinds in
[004 R12](../004-attendance-and-cover/research.md#r12-family-visibility-notifications-and-the-outbox).
In the outbox consumer, look up the event inside the entered school, derive a source reference
and audience at delivery, and create deduplicated inbox items and alert intent before setting
`processed_at`. Generated event text is rendered from Fluent and authorised live source data
with no copied sensitive details. Take the relevant 004 database functions through their
integration readiness gates. Replace the devserver's mark-only consumer with the shared
projection. Record a per-environment cutover: process still-valid unprocessed events within
the new 23-hour alert window, keep older event records, and avoid sending stale alerts.
Processed events from the local stub are kept as history and tested by generating fresh events.

**Rationale.** The existing queue and sweeper already handle the producer side. Staff alerts
respect effective memberships and the intended coordinator, substitute or teacher-of-record
assignment. The guardian's current matching verified link must also carry
`receives_attendance`. Group families receive cover notices only from a separately authorised
school publication. Access to an attendance item follows 004's released records and 005's
recipient scope.

**Alternatives considered.** Making a parallel attendance notifier would split deduplication
and risk sending a message without its in-app item.

## R6. Discreet alerts across Android, web and email

**Decision.** Sign-in or role switching resumes an opaque same-origin item locator for the
intended role. Re-apply normal authorization before any content is shown. Lock-screen push and
email copy contain the school name, Fluent generic prompt and locator only. Neither provider
nor OS receives a notice title, body, child or thread text. Use FCM HTTP v1 with per-target
tokens and an expiry-aware Worker OAuth cache. Use standards Web Push encryption and VAPID
on Worker Web Crypto. Register only via a user action, handle Android permission and token
refresh and invalidate bindings on sign-out, expiry, opt-out or provider revocation.
Use verified Android App Links for the inbox opener and existing invitation route, with the
same URLs serving a web fallback. Manage the association file with release signing inputs.
Validate browser subscription URLs against explicit provider HTTPS origins, with no redirects
and validated key encoding. Keep destination data write-only in the API, out of logs, and
purge unusable credentials. The iPhone route is the installed web app on supported systems.
Android and web retain the inbox without device permission.

**Decision.** Interpret the requested email channel as opt-in notice fallback in the current
role when there is no active push destination. Use the account email established by
001 code sign-in or emailed invitation acceptance, without copying it to inbox tables or
queue bodies. The existing product account creation path requires invitation acceptance.
Resolve current active membership and account in a narrow system function. Demo uses
fictional addresses. Keep the existing Resend port via a school-aware 005 adapter. Persist a
scoped quota reservation atomically across notice and
invitation consumers against the existing daily allowance, including the dedicated OTP
reserve. Resolve address and route just before sending. After a provider attempt, skip a
retry if the address or rendered request changed, to avoid replaying a key with a different
request. Keep attempts inside the provider's 24-hour idempotency window.

**Rationale.** Standard ports preserve consent and let the web and Android use transports
appropriate to each platform. One shared email allowance protects sign-in and avoids working
around the existing free-tier design.

**Alternatives considered.** Emailing everyone by default exceeds pilot scope and quota.
Provider topics cannot honor membership rechecks. Embedded text in a push would disclose
details without sign-in. Sources: [FCM HTTP v1](https://firebase.google.com/docs/cloud-messaging/send/v1-api),
[FCM Android setup](https://firebase.google.com/docs/cloud-messaging/android/get-started),
[FCM errors](https://firebase.google.com/docs/cloud-messaging/error-codes),
[WebKit Home Screen push](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/),
[RFC 8291](https://www.rfc-editor.org/rfc/rfc8291.html), [RFC 8292](https://www.rfc-editor.org/rfc/rfc8292.html),
[Worker Web Crypto](https://developers.cloudflare.com/workers/runtime-apis/web-crypto/),
[Resend idempotency](https://resend.com/docs/dashboard/emails/idempotency-keys).

## R7. Make both demo sends real mailbox writes

**Decision.** Register distinct demo push and notice email adapters in the same outbound
composition used by the local and Worker builds. Both receive school and dispatch identity and
call the demo mailbox through the unforgeable school job context. Extend the demo-only
function/table with a nullable logical dispatch key, unique when supplied within a school.
Existing invitations keep their current store path. 005 always supplies a key. On replay the
insert returns the existing result. Use fictional recipient labels or addresses and generic
rendered copy, and put the app locator in the body without exposing device credentials.
A demo toggle or seeded device is simulated, with no FCM/browser subscription request.
Demo builds exclude provider constructors, credentials and the real email queue path while
keeping internal queue dispatch. Keep a due-work check on demo seed rows so opening a copy
does not send alerts. Fixture data uses terminal intents/dispatches and copies/remaps
school, notice, thread and request IDs automatically through 010's template rules.

**Rationale.** `DemoMailer::send(&Email)` currently has no school and returns success
without writing. An in-copy round trip for each port, replay, and a cross-copy negative
check are required alongside the sender-wiring check. This also applies to the demo
devserver. The preview and notification behaviour must be testable locally without external
credentials.

**Alternatives considered.** An in-memory test sink or logging the send does not let the
visitor open it in the demo mailbox. Passing a real provider token into the demo is unnecessary.
