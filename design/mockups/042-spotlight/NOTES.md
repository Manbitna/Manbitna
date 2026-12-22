# 042 · One field for people, pages and actions

Founder review pending. Run the repository's local server and open /design/mockups/042-spotlight/. Choose a role and scenario to compare desktop, iPhone, Android and narrow web. Use Try full screen for keyboard and viewport testing. The native frames simulate layout in HTML. The surrounding shell and destinations are abbreviated. No writes or real records.

## The interaction to test

Open بحث وإجراءات from the web rail, phone Home or existing School field. Keep the current school and role visible. With no query show common permitted tasks and destinations. Try مريم, ملاحظه, ملاحظة مريم and مريم ملاحظة as director. Use class and family name to distinguish the two pupils. Pick a person to see their actions, or start with an action and choose a pupil. A combined query goes straight to the matching draft. Try مراسلة مريم as guardian. Back returns to results. Clearing restores shortcuts.

## Research and judgement

* [Apple Spotlight and App Intents](https://developer.apple.com/videos/play/wwdc2026/345/) connects searchable content with actions. Keep the person as an argument when launching a task. Keep school data inside the signed-in app.
* [GitHub command palette](https://docs.github.com/en/get-started/accessibility/github-command-palette) puts navigation and commands behind a keyboard shortcut. Offer ⌘K or Ctrl K plus a visible field. Use ordinary Arabic words without a mode switch or prefix.
* [Android search bar](https://developer.android.com/develop/ui/compose/components/search-bar) places suggestions under the field. Keep the field fixed while results scroll. On phones expand the sheet above the keyboard and preserve native keyboard dismissal, Back and swipe gestures.
* [W3C combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) informs active option, arrows, Enter and Escape. Maintain editing focus and one target per option. Announce loading and result counts. Restore focus to the launcher on dismissal.

These are design hypotheses. Test with Arabic-speaking staff and guardians on actual phones. Ask them to find the correct Maryam, start a note without leaving search to find the pupil again, and back out. Record wrong-person selections, taps, completion time and whether the keyboard hides the first match. Target zero wrong-person drafts and one selection after a precise combined query.

## Decisions for review

1. Which shortcuts come first? Recommend three to four role-specific actions. Keep names and past searches off the idle screen on shared devices.
2. How broad should matching be? Recommend curated Arabic verb aliases and deterministic token matching in either order. Rank exact names first, then prefixes, then partial matches. Cap each group with a route to all results. The prototype uses a small unranked fixture.
3. How far can Enter go? Recommend navigation or a prefilled form only. Keep submission, validation and audit in the existing workflow. Preserve unsaved work on dismissal.
4. Where should this appear? Keep the School field and web rail, add a Home shortcut on phones, and preserve local filters inside directories.

## Scope for specification after approval

Extend 025 FR-001–007 and 033 FR-002/006/007/010. Replace the people handoff with inline authorised matches. Preserve services, announcements, rooms, groups, families, staff, directory links and manual web fallback. Keep 027 dated session filters separate. Use existing Arabic normalisation, Fluent, school styles, preference digits, two-character server threshold, 300 ms debounce and latest-response checks. Local fixtures here respond immediately. Add loading, retry, revoked-access and offline checks. Clear state on context change.

Require identical eligible actions on web, Android and iPhone (017 FR-003). Recheck grants when listing, opening and submitting. Test another tenant, unrelated child, expired cover, dual role, sibling with another payer, restricted finance and contact fields. No history storage, OS indexing or query logging. No new school records, demo seed, sender, mailbox adapter, push event or MCP operation proposed. Reuse existing authorised routes and ports. Test a second palette, RTL, zoom, TalkBack and VoiceOver before shipping.
