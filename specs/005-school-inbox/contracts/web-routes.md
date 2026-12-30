# Web routes: 005 School Inbox

Use `/{role}/inbox` on school subdomains and `/s/{slug}/{role}/inbox` elsewhere as `{inbox}`.
The server enters the 001 school and role context and calls the same app services as the Android
API. Links, independent form POSTs
and htmx fragments expose the same actions. Enforce the 001 session and CSRF convention on
mutations. Full page requests redirect after successful form writes except where the authorized
result is the new page. Private HTML and API responses use `Cache-Control: no-store`. Use the
API's stable error codes and render them through Fluent.

| Method and route | Viewed or submitted | API operations |
|---|---|---|
| GET `{inbox}` | Received, sent or archive list and authorized unread count. A family can filter by current child. Pins precede other notices on the pin date. Outstanding recipients see a reminder on the original notice. | `listInboxNotices` |
| GET `{inbox}/options` | Scoped group, staff and family options from compose, settings or private contact form. | `getInboxOptions` |
| GET/POST `{inbox}/compose` | The empty composer (or one prefilled with groups, a pupil or a discussion). GET saves nothing; the first save or typed text creates the draft (FR-038). | `createInboxDraft` |
| GET `{inbox}/drafts` | Own drafts. | `listInboxDrafts`, `createInboxDraft` |
| GET/POST `{inbox}/drafts/{id}` | Edit or autosave with revision and scoped encrypted pending-draft recovery. Provide a deliberate save without JavaScript. | `getInboxDraft`, `saveInboxDraft` |
| POST `{inbox}/drafts/{id}/preview` and `…/publish` | Preview school, class labels and unique count, confirm the revision and digest. An empty audience cannot be confirmed (FR-037). Publishing redirects to the notice with `?sent=<count>` (FR-040). A changed set returns an updated preview action. | `previewInboxAudience`, `publishInboxNotice` |
| GET `{inbox}/notices/{id}` and `…/history` | Current authorized notice and saved versions. The notice page is the display: answering a navigation by a recipient to the current, unarchived revision it records the opening once (a revisit writes nothing, and it never acknowledges). `HEAD`, a scripted fetch, the history page, the sender's or office's own reading and an archived notice record nothing. A request made ahead of any tap (`Sec-Purpose`, `Purpose`, `X-Purpose` or `X-Moz` naming prefetch, prerender or preview) is answered `425` and shows nothing, so the real navigation reaches the server. No JavaScript is involved (015 FR-026). | `getInboxNotice`, `listInboxNoticeHistory` |
| POST `{inbox}/notices/{id}/acknowledgements` and `…/opened` | The notice page's one explicit act is acknowledging the rendered revision (a form post with `command` and `revision`); when no opening is recorded yet it records the opening with it, in the same transaction, and a repeat adds nothing. `…/opened` stays for a caller that displays the notice itself; the web pages render no "mark as opened" action. Received list rows are plain links to the notice page. | `openInboxNotice`, `acknowledgeInboxNotice` |
| GET `{inbox}/notices/{id}/recipients` | Authorised sender and office status list. A call action is available only under current follow-up and contact rights. | `listInboxRecipientStatus` |
| POST `{inbox}/notices/{id}/reminders`, `…/recipients/{id}/calls`, `…/corrections`, `…/archive` | Act on authorized outstanding recipients; record a call before opening the dialer; append a correction or archive with reason. A non-JS call form returns a confirmation page with a `tel:` link. | `remindInboxRecipients`, `startInboxGuardianCall`, `correctInboxNotice`, `archiveInboxNotice` |
| GET/POST `{inbox}/threads` | Own, assigned and eligible handover queues. A second reply to the same notice about the same child continues its thread (FR-042). Start a notice reply, guardian or eligible student enquiry, or teacher private contact. | `listInboxThreads`, `createInboxThread` |
| GET `{inbox}/threads/{id}` | Oldest first. Opening it moves the reader's own unread position (FR-043). Only active participants and assignee may open private detail. | `getInboxThread` |
| POST `{inbox}/threads/{id}/reviews`, `…/messages`, `…/assignment`, `…/resolve` | Explicit audit reason opens one review page. Only the same frozen page may be replayed for up to five minutes. Participant actions use current rights. | `reviewInboxThread`, `postInboxMessage`, `assignInboxThread`, `resolveInboxThread` |
| GET `{inbox}/preferences`, POST `…/email`, `{inbox}/devices`, and `{inbox}/devices/{id}/revoke` | Show consent switches; register supported browser push on user gesture and allow removal. Demo uses a simulated toggle. | `getInboxPreferences`, `setInboxEmailPreference`, `registerInboxDevice`, `revokeInboxDevice` |
| GET/POST `{inbox}/settings` | Manage school duties, student age ranges and sender correction policy. | `getInboxSettings`, `setInboxSettings` |
| GET `/inbox/open/{locator}` | 001 sign-in if needed then confirm/switch exact role and redirect (303) to the authorized notice page. Strict same-origin return path. Never mark opened during link resolution; the notice page it leads to records the opening when it is displayed. | `resolveInboxLink` |
| Existing invitation page `/i/{token}` | Show branded install/open actions, and a web continue option. Resume the intended school invitation through 001. | 001 invitation routes |

## Browser and installed web app

Use 009 notices, private thread, badge, lists, search, dialog and empty-state components. For the
web, use logical CSS and isolate mixed-script values; use the same labels and focus order on
Android. Pass opaque item paths to Web Push. `static/sw/push.js` is imported by 004's service
worker dispatcher at `/sw.js`. New school-subdomain subscriptions use scope `/`. Other
subscriptions use `/s/` and existing subscriptions stay on their original scope.
The worker shows the generic payload under a stable tag and navigates to the same-origin inbox
opener. It stores no private inbox content. Register
only when feature detection passes and the user takes an explicit action. Do not request
notification permission or external subscriptions in demo. Keep the inbox island inside the
compressed JS budget; the page stays usable when push or JavaScript is unavailable.
