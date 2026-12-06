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
        completionHandler([.banner, .list])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping @Sendable () -> Void
    ) {
        let route = response.actionIdentifier == UNNotificationDefaultActionIdentifier
            ? router.route(notification: response.notification.request.content.userInfo)
            : .external
        Task { @MainActor in
            self.receive(route)
            completionHandler()
        }
    }
}
