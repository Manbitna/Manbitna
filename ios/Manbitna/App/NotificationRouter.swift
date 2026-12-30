import Foundation
import UserNotifications

/// Notification delegate (FR-017, FR-018): shows an alert that arrives while the app is open as a
/// banner and in the list, and turns a tap into a `LinkRoute` through `LinkRouter`.
///
/// It decides nothing about school or role. The route goes to whoever called `connect` (the app
/// model), which switches school and role explicitly, asks first when a task is in progress, and
/// re-checks access through the API, showing "no longer available" when refused (FR-011).
/// A tap with no recognised `path` is ignored: there is nothing to open.
@MainActor
final class NotificationRouter: NSObject, UNUserNotificationCenterDelegate {
    private nonisolated let router: LinkRouter
    private var handler: (@MainActor (LinkRoute) -> Void)?
    /// A tap that launched the app arrives before the app model exists; it waits for `connect`.
    private var pending: LinkRoute?

    init(router: LinkRouter = LinkRouter()) {
        self.router = router
    }

    /// Makes this the center's delegate. Call before the app finishes launching, or a launching tap is lost.
    func install(on center: UNUserNotificationCenter = .current()) {
        center.delegate = self
    }

    /// Where routes go. A route that arrived earlier is delivered now.
    func connect(_ handler: @escaping @MainActor (LinkRoute) -> Void) {
        self.handler = handler
        if let route = pending {
            pending = nil
            handler(route)
        }
    }

    func disconnect() {
        handler = nil
    }

    /// Entry point for the tap, also used by tests.
    func receive(_ route: LinkRoute) {
        guard route != .external else { return }
        if let handler { handler(route) } else { pending = route }
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping @Sendable (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list, .sound])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping @Sendable () -> Void
    ) {
        let userInfo = response.notification.request.content.userInfo
        let route: LinkRoute
        switch response.actionIdentifier {
        case UNNotificationDefaultActionIdentifier:
            route = router.route(notification: userInfo)
        case PresenceNotifications.comingAction, PresenceNotifications.callMeAction:
            // 038 FR-031: a quick reply; the system asked for the unlock first (authentication required).
            if case .inboxOpen(let locator, _, _) = router.route(notification: userInfo) {
                route = .presenceReply(locator: locator, action: response.actionIdentifier)
            } else {
                route = .external
            }
        default:
            route = .external
        }
        Task { @MainActor in
            self.receive(route)
            completionHandler()
        }
    }
}

/// 038 FR-031: the notification category of an urgent presence request (APNs `aps.category`), with its two
/// quick replies. Both need the phone unlocked; neither asks for an arrival time.
enum PresenceNotifications {
    static let category = "PRESENCE_URGENT"
    static let comingAction = "presence.coming"
    static let callMeAction = "presence.call_me"

    static func category(_ l10n: L10n) -> UNNotificationCategory {
        UNNotificationCategory(
            identifier: category,
            actions: [
                UNNotificationAction(identifier: comingAction, title: l10n.t("presence-app-quick-coming"), options: [.authenticationRequired]),
                UNNotificationAction(identifier: callMeAction, title: l10n.t("presence-app-quick-call-me"), options: [.authenticationRequired]),
            ],
            intentIdentifiers: []
        )
    }

    /// Registers the category in the app's language (called again when the language changes).
    static func register(_ l10n: L10n, center: UNUserNotificationCenter = .current()) {
        center.setNotificationCategories([category(l10n)])
    }
}
