# 044 · Spotlight playground

Round 2 requested by founder. Design approval pending. Open /design/mockups/044-spotlight/ on the repository server. HTML simulates each platform with fictional fixtures. Only the prototype changes. The school shell and destination screens are abbreviated.

## Play through the decisions

* Compare roles mirrors the same input across four fictional accounts. The shared field and example buttons control the comparison. Selecting a single role shows desktop, iPhone, Android and narrow web. Full screen opens that role, defaulting to director. The closed state is available through إغلاق. Reopen from the rail, Home field or Ctrl/⌘ K.
* Type مريم. Choose a record or press Tab on it to browse its actions. Arrow keys move the highlight, Enter opens, Escape goes back. Try an action first with ملاحظة and choose a pupil, then try مريم ملاحظه. A combined query skips the picker. Confirmation is simulated and never writes.
* Turn on Show scores. Search غياب مريم as teacher. Switching Third A to Fourth B reverses the two pupils. With usage enabled the active pupil earns 98 and the other 78. Turn usage off to remove eight points from each. The guardian and finance officer have no matching workflow.
* Select Ahmed's profile and search دفع. Now type دفع مريم to override the implied pupil. Inapplicable contexts fall back to Home as shown in the frame caption. Try حفظ مريم, رسالة الثالثة, اتصال ولي مريم, يوسف, قاعة and وصل. Clear the query to compare common actions.
* These scenarios use mock grants. Director has tuition and guardian contact access. Teacher has two assigned classes. Guardian has one linked pupil and one assigned receipt. Finance has tuition access. Production grants must be checked independently on every read and action.

## How to read the score

registry.js maps each command to a target type, roles, icon, title, aliases and destination type. Filter before combining candidates. Each typed term must match. Exact tokens precede aliases and prefixes, then partial matches. Within each tier sort descending by the sum below. Ties prefer records then fixture order. The initial list caps records and actions at three each and pages at two. عرض الكل expands the list.

1. Text averages token scores. Exact 50, alias 46, prefix 41, substring 30. Inferred actions from a name alone cap text at 39 and appear in the partial tier.
2. Intent gives 20 for an explicit match, 10 for an inferred action. Idle shortcuts get zero text and intent.
3. Context gives 15 for active class, current pupil or relevant finance actions.
4. Usage gives 10, 8, 6 or 4 for the role's four seeded habits. No usage learning or persistent history.
5. Urgency gives 5 for active-class attendance. Both classes have a pending register when selected.

## Research and judgement

* [Apple Spotlight and App Intents](https://developer.apple.com/videos/play/wwdc2026/345/) connects searchable content with actions. Keep the person as an argument when launching a task. Keep school data inside the signed-in app.
* [GitHub command palette](https://docs.github.com/en/get-started/accessibility/github-command-palette) puts navigation and commands behind a keyboard shortcut. Offer ⌘K or Ctrl K plus a visible field. Use ordinary Arabic words without a mode switch or prefix.
* [Android search bar](https://developer.android.com/develop/ui/compose/components/search-bar) places suggestions under the field. Keep the field fixed while results scroll. On phones expand the sheet above the keyboard and preserve native keyboard dismissal, Back and swipe gestures.
* [W3C combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) informs active option, arrows, Enter and Escape. Maintain editing focus and one target per option. Announce loading and result counts. Restore focus to the launcher on dismissal.

These are design hypotheses. Test with Arabic-speaking staff and guardians on actual phones. Ask them to find the correct Maryam, start a note without leaving search to find the pupil again, and back out. Record wrong-person selections, taps, completion time and whether the keyboard hides the first match. Target zero wrong-person drafts and one selection after a precise combined query.

## Decisions for review

1. Which shortcuts come first? Recommend three to four role-specific actions. Keep names and past searches off the idle screen on shared devices.
2. How broad should matching be? Recommend curated Arabic verb aliases and deterministic token matching in either order. Rank exact names first, then prefixes, then partial matches. Cap each group with a route to all results. The prototype uses small ranked fixtures.
3. How far can Enter go? Recommend navigation or a prefilled form only. Keep submission, validation and audit in the existing workflow. Preserve unsaved work on dismissal.
4. Where should this appear? Keep the School field and web rail, add a Home shortcut on phones, and preserve local filters inside directories.

## Scope for specification after approval

Extend 025 FR-001–007 and 033 FR-002/006/007/010. Replace the people handoff with inline authorised matches. Preserve services, announcements, rooms, groups, families, staff, directory links and manual web fallback. Keep 027 dated session filters separate. Use existing Arabic normalisation, Fluent, school styles, preference digits, two-character server threshold, 300 ms debounce and latest-response checks. Local fixtures here respond immediately. Add loading, retry, revoked-access and offline checks. Clear state on context change.

Require identical eligible actions on web, Android and iPhone (017 FR-003). Recheck grants when listing, opening and submitting. Test another tenant, unrelated child, expired cover, dual role, sibling with another payer, restricted finance and contact fields. No history storage, OS indexing or query logging. No new school records, demo seed, sender, mailbox adapter, push event or MCP operation proposed. Reuse existing authorised routes and ports. Test a second palette, RTL, zoom, TalkBack and VoiceOver before shipping.
