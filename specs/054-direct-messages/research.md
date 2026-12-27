# Research: 054 direct messages

## R1. Where direct messages live

**Decision**: a third kind, `direct`, of the 031 `conversations` table.

**Rationale**: posts, ordering, retries, live refresh, search, unread, mute, reports, outbox, and push and email
through 037/050 already work for any conversation the person is eligible for. Adding one eligibility branch gets
all of them, demo mailbox included.

**Rejected**: 005 `inbox_threads`. They are anchored on a pupil or a notice, have no unread or search, and their
CHECK forbids a staff-to-staff pair. A new pair of tables would copy 031.

## R2. Who the two people are

**Decision**: two membership ids, ordered, on the conversation row, unique per school. A person with two roles has
one conversation per role. No segments, no member window, history floor 0, no moderator.

**Rationale**: the unique index settles two people starting at once. A null moderator means no code path can grant a
third person access through the moderator branch.

**Watch**: queries that say `kind = 'notice_discussion' THEN 0 ELSE w.history_from_pos` must become
`kind <> 'group_room'`, or a recipient would see only the latest message.

## R3. Where the rules live

**Decision**: `domain::conversations::may_message(a, b, teaches)` in Rust; SQL answers only "is this actor one of the
two, with a live membership (and, for a guardian, a current verified link)". Reading needs that; sending also needs
`may_message` in either direction.

**Rationale**: the founder's preference for rules in `crates/domain`; `may_message` is unit-testable without a database.
No new SQL function and no extra RLS policy; the access suite covers third persons and other schools.

## R4. Old mobile builds

**Decision**: the existing `GET /conversations` never returns `direct`. The new list is a new endpoint.

**Rationale**: the generated Kotlin and Swift clients decode `kind` as a closed enum; an installed app would fail on
an unknown value. A push that deep-links an old build to a direct conversation shows that build's error page.

## R5. One list

**Decision**: the server merges the conversation list and the 005 thread list (Mine, plus Office and Handover for those
who have them) by last activity, keyset on time.

**Gaps found, not filled here**:
- Old private threads keep no read position, so their rows carry no unread count.
- Their messages have no normalised text, so search finds them by name, not by words.

## R6. Cost per request (10 ms CPU)

The room list resolves members once per conversation. A direct row must skip that (always two) and take the other
person's name and role by join. One query for the list, not one per conversation.

## R7. Reviewed access and reports

**Decision**: a report is the existing report of a message. Open reports on direct conversations are listed for the
director and administrators (not their own conversations), who can mark them reviewed or dismissed; opening one records a reason in `conversation_reviews` and in the audit trail, shows posts written
before the review, and lasts five minutes, as 005 threads do. Participants see each review in the conversation.

**Consequence**: a conversation nobody reported cannot be opened from any screen. Listing all pairs for the office
would reveal who writes to whom.

## R8. Alerts

The 0084 trigger on `conversation_posts` already captures direct posts. In `feature_scope.sql`, a direct post takes
the `private_messages` category instead of `conversations`, so the existing switches apply. Text stays generic.

## R9. Message length

2,000 characters, the conversation limit, not the 4,000 of old threads. Spec amended.
