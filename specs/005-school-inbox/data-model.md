# Data model: 005 School Inbox, Notices and Parent App

## Conventions

005 product tables use the same tenant RLS helper, unforgeable context and composite school
foreign keys as 001–004. Every table below has a UUID identity and owning school. Foreign keys
within the school include the school key. The only global data reached by 005 is the existing
001 account infrastructure through narrow authorised functions and provider-quota accounting
with no school records or identifiers. Search paths are fixed in definer functions. Revoke all
new functions from PUBLIC and allowlist only app-callable entry points. System-scoped mailbox
writes exist only in the demo database.

Use school-local dates for memberships, qualifying relationships, age policy and pin expiration.
Keep event timestamps as UTC instants. Record the acting membership or the 001 system actor on
history rows. References to accounts or auth sessions require a scoped validation by 001, with
no direct grant on their tables. In the model below, each field name is a canonical task citation.

### Draft · `inbox_drafts`

| Field | Constraints |
|---|---|
| Draft.owner | Authoring membership. Only that active membership can read or mutate the draft. |
| Draft.body | Text, at most 4,000 Unicode code points. May be blank while drafting. |
| Draft.selection | A validated audience mode and sorted unique same-school IDs. Modes are all staff, teachers only, selected staff, all guardians, or groups with students, guardians or both. Modes other than selected staff and groups carry no related IDs. Selected staff and groups each require at least one ID from their matching set before preview. Draft storage allows an incomplete selection. |
| Draft.flags | Important and acknowledgement booleans. Optional pin date, inclusive in the school timezone. |
| Draft.revision | Positive revision, increments on each save using compare-and-set. |
| Draft.published_notice | Nullable until the single corresponding publish. Once set the draft is sealed. |

The persisted selection references ordinary 001/003 records. No preview row is needed. The
server compares a digest of the canonical rows derived from the exact current draft, actor
and audience before publishing.

### Notice · `inbox_notices`

| Field | Constraints |
|---|---|
| Notice.origin | Either a manual publication with author membership and office/teacher attribution stamped at publish, or a generated 004 event with its unique same-school outbox reference and system actor. Attribution uses the school office or the named teacher. |
| Notice.published_at | Required, immutable instant. |
| Notice.audience_kind | Required and immutable, mirrors the published draft's mode or is a type derived from the 004 event. The all-guardians kind is school-wide for child filters. |

An archive is represented in NoticeRevision. Published rows and the audience are immutable.

### NoticeRevision · `inbox_notice_revisions`

| Field | Constraints |
|---|---|
| NoticeRevision.notice | Required parent notice. |
| NoticeRevision.sequence | Positive and unique per notice. Sequence 1 is publication. Appending checks the expected current sequence. |
| NoticeRevision.kind | Published, minor correction, significant correction or archived. Archive is terminal. |
| NoticeRevision.body | Nonblank 1–4,000 Unicode code points for manual publications and corrections. Null for generated notices and archive events. |
| NoticeRevision.flags | Publication keeps Draft.flags. Corrections inherit them and can request a new acknowledgement on a significant correction. First-time acknowledgement also enables the flag. Archive inherits previous state for history. |
| NoticeRevision.ack_epoch | Starts at 1. Increases only for a significant correction requesting fresh acknowledgement. |
| NoticeRevision.actor_and_reason | Actor and timestamp required. A nonblank 1–500 code point reason is required for corrections and archive. |

### Recipient · `inbox_recipients`

| Field | Constraints |
|---|---|
| Recipient.notice | Required notice. |
| Recipient.context | Same-school person and addressed role, unique per notice together. A guardian without an account may have this row. |

### RecipientPath · `inbox_recipient_paths`

| Field | Constraints |
|---|---|
| RecipientPath.recipient | Required recipient. |
| RecipientPath.basis | Unique per recipient and basis. Staff uses the saved staff membership. Student uses its student ID and optionally a group. Guardian uses the saved verified guardian link, child, and optionally a group. These are mutually exclusive shapes. Child and guardian link endpoints must agree with the recipient. |
| RecipientPath.class_label | Saved label, present exactly when there is a saved group. A revoked path supplies no label, child or count to a read projection. |

Current staff uses the matching saved membership. Family uses the matching live verified link
or a verified, gapless successor of the same guardian and child pair under 002 history.
Student uses its own active record and role. A staff role later recreated with a different
membership does not restore old staff notices. A guardian with at least one valid path retains
the notice. A new qualifying path never adds an old recipient. Payer scope is irrelevant.
Generated notices require both a valid saved path and the 004 source-specific rule.

### RecipientReceipt · `inbox_recipient_receipts`

| Field | Constraints |
|---|---|
| RecipientReceipt.recipient | Required recipient whose active role performed the action. |
| RecipientReceipt.epoch_and_event | Positive acknowledgement epoch plus opened/acknowledged, unique per recipient and event. Acknowledgement requires the current notice sequence and a notice that requests it; it records the opened receipt of that epoch with it when none exists (015 FR-026), in the same transaction, so an acknowledgement never lacks an opening. An opening never records an acknowledgement. |
| RecipientReceipt.actor_at | Active membership and timestamp of the first matching action, immutable. |

### Thread · `inbox_threads`

| Field | Constraints |
|---|---|
| Thread.origin | Notice reply or direct enquiry/contact. A notice reply is unique per notice, initiating person, contextual role and child (null counts as a value). For replies initiated by a teacher or office recipient without a child, only the office reply path is available. |
| Thread.family_scope | Saved initiating or addressed person and role. Required child and qualifying link for a family thread, child and self for a student thread, no child for staff replies to the office. |
| Thread.destination | Either office queue or a single named teacher membership. Sender/recipient participants stay fixed. For student replies, the destination is the originating teacher or office. |

### ThreadEvent · `inbox_thread_events`

| Field | Constraints |
|---|---|
| ThreadEvent.thread | Required thread, with append serialized per thread. |
| ThreadEvent.kind | Assigned, opened, resolved or reviewed. Creation opens a thread. Creation of an office thread also assigns its default active assignee or backup when available. Named teacher conversations have no office assignment. |
| ThreadEvent.assignee | Required active same-school staff membership only on assignment. Each newer assignment supersedes the older one. |
| ThreadEvent.actor_and_reason | Actor and instant required. Review requires a nonblank 1–500 code point reason visible with the reviewer and time. Assignment and state changes record an audit reason (a localized action code when no free text is required). |

A designated office backup can use handover metadata when no primary is available. It includes
only the thread locator, queue state and last activity time. A review event is inserted before
returning any message page and committed with the audit event. Store the frozen page anchor
as the command result, with a five-minute replay window measured from the recorded review.

### Message · `inbox_messages`

| Field | Constraints |
|---|---|
| Message.thread | Required thread. A participant reply to a resolved office thread appends an open event in the same transaction. |
| Message.author | Active participant membership or currently assigned office staff. Reviewers cannot post through review privilege. |
| Message.body | Nonblank 1–4,000 Unicode code points. Immutable. |
| Message.sent_at | Required instant. |

### ThreadRead · `inbox_thread_reads` *(added 2026-12-29, FR-043)*

| Field | Constraints |
|---|---|
| ThreadRead.thread_and_member | One row per thread and membership. Tenant RLS, narrowed to the member's own row: nobody else can read or write it. |
| ThreadRead.read_at | Time of the newest message the member has displayed. Only moves forward. The unread count is the messages of others sent after it. Reviewing under FR-014 writes no row. Threads that existed at migration count as read. |

### Reminder · `inbox_reminders`

| Field | Constraints |
|---|---|
| Reminder.notice_epoch | Required notice and its current acknowledgement epoch. Any published active notice can be reminded. Outstanding means not acknowledged, or not opened when no acknowledgement is asked (FR-019). |
| Reminder.targets | Set of outstanding eligible recipient IDs stamped with the action, stored as same-school relation rows. External delivery and the in-app reminder indicator both intersect that set with recipients still outstanding in the current epoch. |
| Reminder.actor_at | Required requesting membership and instant. Retries reuse the original reminder through the command receipt. |

### InboxSettings · `inbox_settings`

| Field | Constraints |
|---|---|
| InboxSettings.duties | Optional overrides for office and urgent follow-up primary/backup roles. Each is an active same-school administrator/director membership. Each pair is distinct. Unset or ended roles use the role defaults in R3. |
| InboxSettings.student_question_ages | Non-overlapping inclusive ranges of nonnegative completed years, off when empty. School policy checks the existing date of birth at each question. |
| InboxSettings.sender_corrections | Boolean, defaults to enabled for the author who retains all original group announcement rights. Office corrections require an active office context. |

One row per school. Changes require the existing school settings permission and audit entries.

### DeviceRegistration · `inbox_devices`

| Field | Constraints |
|---|---|
| DeviceRegistration.owner | Active membership and the verified owning 001 auth session for the registering installation. Joining the same installation to another role under that session requires an explicit registration. |
| DeviceRegistration.destination | Kind `fcm`, `web_push`, or demo-only `demo`. Only the matching payload is accepted: bounded opaque FCM token, allowlisted HTTPS endpoint and validated P-256/auth keys, or a simulated destination derived from the demo auth session. Each live destination is unique per context. Reassign or revoke mappings within the school when a destination changes session owner. |
| DeviceRegistration.lifecycle | Opt-in stamp, expiry, optional revocation, with renewal and sign-out cleanup. The sender checks owning session validity and current registration. Delete stale credentials after revocation or expiry. |

No destination data is returned to callers or put in queues, diagnostics or the demo mailbox.

### EmailPreference · `inbox_email_preferences`

| Field | Constraints |
|---|---|
| EmailPreference.owner | Unique per active school membership. |
| EmailPreference.enabled_at | Null until explicit opt-in, null when withdrawn. Verified address is resolved through 001 at dispatch. No address stored here. |

### AlertIntent · `inbox_alert_intents`

| Field | Constraints |
|---|---|
| AlertIntent.cause | Exactly one publication, significant correction, reminder or 004 event. Unique per logical cause, with same-school references. |
| AlertIntent.progress | Bounded keyset cursor and pending/complete progress, restartable after an expired lease. Intent creation is atomic with the notice or 004 projection. |

### Dispatch · `inbox_dispatches`

| Field | Constraints |
|---|---|
| Dispatch.target | Required intent and recipient. A push dispatch keeps the immutable original registration UUID as its non-credential target identity, plus a separate nullable live FK that can be cleared on credential purge. Email has one target per recipient and no registration. Uniqueness per intent, recipient, channel and target identity survives purge. |
| Dispatch.progress | Pending, leased, accepted, skipped or failed. Lease owner and expiry, bounded attempts, next due time and terminal reason code. Never treat provider acceptance as opened. Never retry past the 23-hour intent alert window, the 004 event deadline where applicable, or the provider's idempotency window. |
| Dispatch.request_fingerprint | Nullable keyed digest of the attempted email routing and rendered request, set on first attempt. Changed retry input ends the attempt without resending to a different address. |

### CommandReceipt · `inbox_command_receipts`

| Field | Constraints |
|---|---|
| CommandReceipt.key | Unique per current membership, operation and client UUID. |
| CommandReceipt.request_and_result | Validated body digest and stored result locator/revision or minimal receipt. Same key and different body returns conflict. Re-check current access before a replay. Do not retain call numbers in receipts. |

### ContactAttempt · existing `family_contact_attempts`

| Field | Constraints |
|---|---|
| ContactAttempt.notice_context | Nullable same-school notice FK, required for new `urgent_notice` purpose only. Existing attendance FK applies to attendance purpose. Use existing student, guardian, number-ID, actor and attempt fields. Do not store dialled digits. Replay returns a tel URI only when the logged number reference is still the qualifying current number. A changed number requires a new authorized attempt. |

### DemoMailboxEntry · existing demo-only `demo_mailbox`

| Field | Constraints |
|---|---|
| DemoMailboxEntry.dispatch_key | Nullable. Required for 005 sends, unique within the current demo copy when supplied. Existing invitation rows may use null. |
| DemoMailboxEntry.channel_kind | Extend existing kind strings with `inbox_push` and `inbox_email`. |

### MailQuotaReservation · existing platform usage infrastructure

| Field | Constraints |
|---|---|
| MailQuotaReservation.key | Opaque provider idempotency key and UTC capacity day, with one charge per key/day. No school or payload columns. |
| MailQuotaReservation.capacity | Atomically reserve non-OTP slots for notices and invitations against the existing quota while protecting the OTP reserve. Expire records only after their quota day and retry window. |

## Claims, indexes and test seed

Index recipient/context and notice/order, valid link paths, current revisions and receipts,
thread participant/current assignment and ordering, and pending intent/dispatch due times.
Archive hides a notice from normal lists, unread totals and new alert work. Authorised recipients
can still open archived history. Scope the same predicates over results and aggregates.

Seed at least one fictional template row in every added tenant table, including reminder
targets. Reuse 010's UUID remap and time shift for links, drafts, settings, notice history and
thread state. Use simulated device destinations, terminal dispatch rows and an empty demo mailbox
for each newly created copy. Quota rows are provider operations in the platform, not template data.
