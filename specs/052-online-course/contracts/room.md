# 052 · Room contract

[OpenAPI](openapi.yaml) defines the nine operations shared by native clients. Generate both clients before implementing screens. The web adapter invokes the same Rust use cases under its session and CSRF checks. All reads and writes include the active membership. Enforce the following conditions on the server even when generated clients accept optional fields.

## Client commands

| Operation | Caller and conditions | Result |
| --- | --- | --- |
| getVoicePolicy, setVoicePolicy | Director with current school context, expected revision on write | Opt in or disable and start closing rooms. Infrastructure availability remains separate. |
| getVoiceAudience | Current teacher or eligible cover | Only assigned subjects and current pupils. Revision covers the eligible roster, assignments and policy. |
| startVoiceLesson | Same authority, reviewed revision, valid subject, whole without IDs or selected with distinct nonempty subset | Return preparing or existing authorised lesson. Conflict on roster change, unavailable quota or another active host. |
| listVoiceLessons, getVoiceLesson | Host, invited pupil or verified guardian. Guardian supplies pupil_id for detail. Lists without a filter return separate cards per authorised child. | No roster or media credentials. A stale invitation shows a generic unavailable state. |
| getVoiceRoster | Current host only | Named seats and hand order. Exclude out-of-scope pupils immediately. |
| admitVoiceParticipant | Host during preparation or recovery, otherwise eligible pupil or acting guardian in live room | Gateway rechecks eligibility after provider work. Return one ephemeral token and expiry in real mode, neither in demo. |
| actOnVoiceLesson | Current version plus the bound seat for participant actions | Return refreshed authorised state. A conflict requires rereading. |

A guardian names the chosen pupil in every seat operation. A student can only occupy their own seat. A host cannot choose a pupil for admission. Join has no grant. Reconnect and confirmed takeover require the current generation. Accepting a turn requires the current grant and generation, an explicit unmute and local permission. All other pupil admissions are listen-only. Host starts muted after microphone preflight. Denial before a teacher start creates no room.

Raise, lower and leave require the current participant generation. Offer, end_turn and remove require the host and a target pupil. End requires the host and confirmation. A host may rejoin before the original deadline after a fresh access check. Reject unrelated fields and ambiguous commands. A hand is unique until lowered or consumed. Moderator actions take effect only after the provider confirms the required change. The app must never present an unconfirmed mute as completed.

A lost admission response requires a new request ID and removal of the earlier generation. A repeated ID with different input or an already issued credential returns 409. Never automatically retry a credential-bearing response. Return 404 for inaccessible objects, 403 for forbidden operations within visible scope, 409 for conflicting state and 503 for unavailable media. If the environment is disabled, the live endpoints are unavailable.

## Public demo

Demo admission always returns `mode=demo` without a token or expiry. Reject any attempt to select a provider through client input. The public demo never issues live credentials, even when requests bypass the UI. Web and API share the copy-wide start limit. Return 429 with `code=demo_voice_start_limit` and `Retry-After` in whole seconds rounded up. Show the wait in the user's language. Never apply this limit to ordinary schools or to returning to an existing lesson.

## Web and app navigation

- Teacher Home and the current group open the same audience form. Search uses the existing 046 selection component. A confirmed start opens the dedicated call page.
- Student Home and the guardian's selected child open an invitation at the membership-scoped voice lesson detail. Web push and opt-in email carry an authenticated destination with a child reference where necessary. Native push waits for the native lesson screens. Recheck context before rendering. Opening a destination never activates audio or downloads the SDK.
- Mount the dedicated web room under the existing school membership route at `voice-lessons/{lessonId}`. Load media only after Start or Join. On refresh require a fresh action. Exclude the room, credentials and participant data from offline caching, prefetch, analytics and history snapshots.
- The web client polls its authorised room page while visible and refreshes on foreground and reconnect. The browser uses POST to the room’s `/admit` and `/connected` routes for short-lived credentials and presence confirmation.
- The assistant connector can read authorised cards and manage existing notification preferences. Exclude admission, microphone, roster moderation and provider actions.

## Provider boundary

The Rust media port prepares an opaque meeting, creates a participant with a server-chosen voice preset, removes a participant, deactivates the meeting and reads active session state for reconciliation. The Worker holds scoped credentials. The devserver and demo bind a simulated implementation. SDK wrappers expose connection state, publication, mute, audio level and leave. Destroy media tracks on sign-out, context switch, removal and end.

Use a 30-second admission window capped by the lesson or cover deadline. Never refresh a participant token in place. Bind each opaque participant to one seat generation. Confirm removal before replacing a listener with a speaker or vice versa. A new listener connection requires fresh authorisation. Official clients must request fresh admission before reconnecting. A new app join with an occupied seat returns 409 and the current generation to an eligible caller. Confirmed takeover checks that generation and waits for removal. A provider-reported second peer invalidates that participant and revokes all its tokens. The host uses the same revocation and fresh admission flow. Copied-token reuse may overlap until provider session reconciliation detects it.

### Provider confirmation and cleanup

On initial teacher connect, Manbitna checks the opaque connection alias against RealtimeKit’s active session before starting the timer and committing the notification intent. A delayed job checks the scheduled deadline. A periodic sweep retries room closure, removes participants whose access expired and revokes admissions found to have duplicate peers. Each job enters one school’s trusted job context before looking up a room. Signed provider callbacks are a follow-up to shorten detection time.

Every request checks current classroom access. An operator disable blocks new admissions. Cleanup can continue with the same provider credentials until all open rooms are inactive. Finish staging validation before enabling real schools.
