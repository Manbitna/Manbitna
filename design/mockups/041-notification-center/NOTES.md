# 041 · Notification center review

Arabic RTL mockup using the school's Waha style and Sidr palette. All examples are fictional. The board contains desktop, Android browser, iPhone browser, Android app and iPhone app views. Start from Home and follow the highlighted entry point. The source view, settings and browser permission actions are simulations.

## Navigation and settings · founder review

The founder asked to see how to reach the center and what happens to notification settings. The founder then shared a production iPhone 16 Pro Max screenshot showing the full school name, context switcher, greeting, date and two primary actions. The revised phone entry is a full-width, labeled row between the hero and «حصص اليوم». It adds no control to the school identity, greeting or hero actions. On the deployed mobile web, the reference shows «المزيد من الصفحات» as a bottom sheet. Add «الإشعارات» immediately above «الرسائل» in that sheet. The founder confirmed that web preferences are not currently exposed in the deployed experience. The 005 form in the source tree is reusable implementation, and this mockup proposes the first visible web entry point from the center. The native iPhone reference additionally shows a register attention card immediately below the hero and an existing School tab alongside Home, Schedule, Scan and Messages. On both native clients, retain the attention block first and put the Notifications row immediately below it, before the day timeline. When there are no attention cards, the row follows the hero. Offer a second route under «المجتمع المدرسي» inside the existing «المدرسة» tab, alongside Messages and discoverable through service search. The review frame expands that section to show the proposed placement. Retain the Account route for preferences. The mockup recreates the layout with fictional identities and uses a long school name to exercise the layout.

| Surface | Entry point | Settings |
| --- | --- | --- |
| Desktop web | Home → «الإشعارات» in the school rail, with unread count | «الإعدادات» in the center header |
| Mobile web | Home → «الإشعارات» below the hero, or More → «الإشعارات» | «الإعدادات» in the center header |
| Android and iPhone | Home → «الإشعارات» below attention cards, or School → «الإشعارات» | «الإعدادات» in the center header |

Use one notification settings destination per school membership. On native apps the center's settings action opens the existing «تفضيلات التنبيهات» screen, also reachable from Account. The native review frame follows the provided iOS screen and retains its email fallback action, required and optional switches, system settings and push activation. Android follows the same routes based on the checked-in Account and preferences screens. On the web, add a visible destination from the center and reuse 005's notification preferences and 037's applicable category controls. The web design groups device delivery, school-role categories and email fallback:

- Device delivery shows browser or operating-system status. Web users can enable or stop delivery for the current browser. iPhone browser users see the Home Screen path before enabling. If permission is blocked, show how to open the browser or device settings. The browser permission dialog follows an explicit tap on Enable.
- Categories apply across devices to the current school membership. Show only applicable categories. Required categories are labelled as such, with no switch. Browser and system permissions still determine delivery on each device.
- Keep the existing separate opt-in for email fallback on eligible notices. The preference screen can be reached without enabling browser or native delivery.

## Direction

- Start with director and administrator memberships. Use the existing recipient rules for each event. Director-only suggestions stay director-only. The first examples are urgent presence escalations, cover work, teacher behaviour notes, suggestions and exceptional sessions.
- Show a chronological feed with «الكل»، «غير مقروءة» and «تحتاج متابعة». Opening a row marks it read for this membership. Mark all as read clears the unread badge and leaves outstanding work in the follow-up filter. That filter follows the current state of the source workflow.
- Send users to the record or work queue that owns the action. The existing Messages and Today surfaces keep their respective journeys. Keep guardian requests and teacher notes on Home and the child's page as in 038 and 040.
- Recheck school, membership and source access for rows, counts and destination links. A notice that is no longer visible also stops contributing to the count. Source acknowledgements and decisions keep their own audit history.

## Web push

- Feature 005 FR-010 already specifies Web Push. The opt-in form, service worker, dispatch adapter and deployment inputs exist. Feature 037 supplies the current categories and audiences. Confirm the full inventory on browsers during staging, including deep links and permissions per school origin.
- After reviewing the mockups, the founder requested a one-time, dismissible setup offer on the next eligible signed-in web visit, including existing sessions. This is specified in 041 FR-013 and FR-020. The preferences action remains available afterward. On supported Android browsers, offer subscriptions in the browser. On iOS/iPadOS 16.4 and later, guide users to Add to Home Screen, then have them open the installed school app and tap enable there. Keep the application usable if permission is denied or unavailable. [WebKit](https://webkit.org/blog/13878/)
- Validate with fictional accounts on physical Android and iPhone devices. A deployed environment needs the Web Push settings listed in the infrastructure runbook. Include delivery with the page closed, opt-out, school switching, sign-out on shared devices and safe opening after access changes.
- Reuse membership category preferences and generic lock-screen wording. Keep the center available if browser push is off. Leave the established urgent phone follow-up in place.
- Demo registrations use the isolated demo mailbox. Production registration and delivery stay off in demo builds.

## Approved design and specification

1. **Initial audience**. Start with the direction (director and administrator, subject to source access). Give web push onboarding to every eligible role. Add other roles to the center once their entry points are agreed.
2. **Follow-up semantics**. Use source workflow state. Exclude routine updates and messages without a work item. Keep unread personal to the current school membership across clients.
3. **History**. The spec uses a rolling 30-day display window for ordinary alerts. Keep outstanding work visible until the source resolves it or access ends. Source retention remains governed by the existing policy.

The founder approved the mockups on 2026-12-21. [Feature 041](../../../specs/041-notification-center/spec.md) specifies the approved design, including the scoped director MCP feed and read-state actions.
