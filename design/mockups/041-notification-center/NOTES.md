# 041 · Notification center review

Arabic RTL mockup using the school's Waha style and Sidr palette. All examples are fictional. The board contains desktop, Android browser, iPhone browser, Android app and iPhone app views. Open a row to see the transition to its source, or try the filters and mark-all-as-read. The source view and browser permission action are simulations.

## Direction

- Put «الإشعارات» in the web rail with an unread count. On phones, put the bell in the school header and keep the existing bottom navigation.
- Start with director and administrator memberships. Use the existing recipient rules for each event. Director-only suggestions stay director-only. The first examples are urgent presence escalations, cover work, teacher behaviour notes, suggestions and exceptional sessions.
- Show a chronological feed with «الكل»، «غير مقروءة» and «تحتاج متابعة». Opening a row marks it read for this membership. Mark all as read clears the unread badge and leaves outstanding work in the follow-up filter. That filter follows the current state of the source workflow.
- Send users to the record or work queue that owns the action. The existing Messages and Today surfaces keep their respective journeys. Keep guardian requests and teacher notes on Home and the child's page as in 038 and 040.
- Recheck school, membership and source access for rows, counts and destination links. A notice that is no longer visible also stops contributing to the count. Source acknowledgements and decisions keep their own audit history.

## Web push

- Feature 005 FR-010 already specifies Web Push. The opt-in form, service worker, dispatch adapter and deployment inputs exist. Feature 037 supplies the current categories and audiences. Confirm the full inventory on browsers during staging, including deep links and permissions per school origin.
- Offer a deliberate enable action from signed-in web notification preferences, surfaced from this center for the direction. On supported Android browsers, offer subscriptions in the browser. On iOS/iPadOS 16.4 and later, guide users to Add to Home Screen, then have them open the installed school app and tap enable there. Keep the application usable if permission is denied or unavailable. [WebKit](https://webkit.org/blog/13878/)
- Validate with fictional accounts on physical Android and iPhone devices. A deployed environment needs the Web Push settings listed in the infrastructure runbook. Include delivery with the page closed, opt-out, school switching, sign-out on shared devices and safe opening after access changes.
- Reuse membership category preferences and generic lock-screen wording. Keep the center available if browser push is off. Leave the established urgent phone follow-up in place.
- Demo registrations use the isolated demo mailbox. Production registration and delivery stay off in demo builds.

## Decisions for review

1. **Initial audience**. Start with the direction (director and administrator, subject to source access). Give web push onboarding to every eligible role. Add other roles to the center once their entry points are agreed.
2. **Follow-up semantics**. Use source workflow state. Exclude routine updates and messages without a work item. Keep unread personal to the current school membership across clients.
3. **History**. Consider a 30-day default display window for ordinary alerts. Keep outstanding work visible until the source resolves it or access ends. Decide storage retention and older history during specification.

After approval, use /speckit-specify for 041 and amend the affected requirements in 005/037 as needed. Plan the event-to-source matrix, per-membership read state, access and replay tests, fictional demo seed and mailbox checks, Android/iPhone navigation parity and whether read-state operations are useful for the director's MCP workflow.
