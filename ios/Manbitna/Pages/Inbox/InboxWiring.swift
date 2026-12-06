import Observation
import SwiftUI
import UIKit
import UserNotifications

// Notifications and links, wired into the app (017 FR-016 to FR-019, research R7, R8). `PushRegistrations`,
// `NotificationRouter` and `LinkRouter` hold the rules; this connects them to the app model, the system
// callbacks and the screen. Nothing here decides access: the school does, when the alert is opened.

/// What the system calls and the app model share: the notification router (installed at launch, so a tap
/// that launches the app is not lost) and the registrations of the current session.
@MainActor
final class NotificationHub {
    static let shared = NotificationHub()

    let router: NotificationRouter
    /// The current session's registrations; the delegate hands APNs answers to them.
    var registrations: PushRegistrations?

    init(router: NotificationRouter = NotificationRouter(router: LinkRouter(apiOrigin: NotificationHub.apiOrigin))) {
        self.router = router
    }

    /// The development server's own address, so its alert links open the app (Android accepts the API origin).
    /// Never in release.
    static var apiOrigin: URL? {
        #if DEBUG || DEMO
        var parts = URLComponents(url: API.configuredBaseURL, resolvingAgainstBaseURL: false)
        parts?.path = ""
        return parts?.url
        #else
        nil
        #endif
    }
}

/// The app delegate SwiftUI needs for the two things it has no scene API for: the notification delegate,
/// installed before launch finishes, and the APNs device token.
@MainActor
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(
        _ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        NotificationHub.shared.router.install()
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        NotificationHub.shared.registrations?.didReceiveDeviceToken(deviceToken)
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: any Error) {
        NotificationHub.shared.registrations?.didFailToRegister(error)
    }
}

/// One per app. Follows the session (registrations, drafts, delivered alerts), receives links and
/// notification taps, and opens an alert through `LinkGate`.
@Observable @MainActor
final class InboxCoordinator {
    /// The current session's device registrations; nil when signed out.
    private(set) var push: PushRegistrations?
    /// The alert being opened, shown over whatever is on screen.
    private(set) var gate: LinkGate?

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private let hub: NotificationHub
    @ObservationIgnored private let links: LinkRouter
    @ObservationIgnored private let openExternally: @MainActor (URL) -> Void
    @ObservationIgnored private var sessionToken: String?
    @ObservationIgnored private var renewedFor: String?
    /// An alert that came while nobody was signed in, or the app was still reading the school's answer.
    @ObservationIgnored private var waiting: String?
    @ObservationIgnored private var lastLink: (url: URL, at: Date)?

    init(
        app: AppModel, hub: NotificationHub = .shared, links: LinkRouter = LinkRouter(apiOrigin: NotificationHub.apiOrigin),
        openExternally: @escaping @MainActor (URL) -> Void = { UIApplication.shared.open($0) }
    ) {
        self.app = app
        self.hub = hub
        self.links = links
        self.openExternally = openExternally
    }

    /// Connects the coordinator to the app model and the notification router. Call once at start-up.
    func install() {
        app.inbox = self
        // Sign-out revokes this session's alert registrations while the session still works. Whatever
        // already waits on sign-out (unsent marks) goes first and may cancel it.
        let previous = app.beforeSignOut
        app.beforeSignOut = { [weak self] in
            if let previous, await previous() == false { return false }
            await self?.push?.unregisterAll()
            return true
        }
        hub.router.connect { [weak self] route in self?.handle(route) }
    }

    // MARK: Session

    /// The session started, changed or ended. Drafts, alerts and registrations belong to one session.
    func sessionChanged() {
        let token = app.session?.token
        guard token != sessionToken else { return }
        if let ended = sessionToken {
            gate = nil
            waiting = nil
            push = nil
            hub.registrations = nil
            renewedFor = nil
            try? DraftRecovery.clearSession(session: ended)
            UNUserNotificationCenter.current().removeAllDeliveredNotifications()
        }
        sessionToken = token
        if let session = app.session {
            let registrations = PushRegistrations(scope: session.fingerprint, api: LivePushRegistrationAPI(api: app.api))
            push = registrations
            hub.registrations = registrations
        }
    }

    private var authenticated: Bool {
        app.session != nil && (app.phase == .inSchool || app.phase == .choosingContext)
    }

    /// The app reached (or left) a state the school confirmed: renew alerts once per session, and open
    /// an alert that was waiting.
    func phaseChanged() {
        guard authenticated else { return }
        if renewedFor != sessionToken {
            renewedFor = sessionToken
            renew()
        }
        if let locator = waiting {
            waiting = nil
            gate = LinkGate(locator: locator)
        }
    }

    func becameActive() {
        guard authenticated else { return }
        renew()
        Task { await push?.refreshPermissionState() }
    }

    private func renew() {
        guard !app.isOffline, let push else { return }
        Task { await push.renewEnrolled() }
    }

    // MARK: Links and taps

    /// A universal link or custom URL the system handed over.
    func handle(url: URL) {
        // SwiftUI can deliver one universal link both as a URL and as a web activity.
        if let last = lastLink, last.url == url, Date().timeIntervalSince(last.at) < 1 { return }
        lastLink = (url, Date())
        let route = links.route(url)
        if route == .external {
            openExternally(url)
        } else {
            handle(route)
        }
    }

    /// A route from a link or a tapped notification.
    func handle(_ route: LinkRoute) {
        switch route {
        case .invitation(let token, _):
            app.pendingInvitationToken = token
        case .inboxOpen(let locator, _):
            if authenticated {
                gate = LinkGate(locator: locator)
            } else {
                waiting = locator
            }
        case .external:
            break
        }
    }

    func dismissGate() {
        gate = nil
    }
}

// MARK: Modifier

extension View {
    /// Receives links, notification taps and session changes for the inbox. Applied to the root content so
    /// the alert is shown over any phase, including the loading that follows a school switch.
    func inboxWiring(model: AppModel) -> some View {
        modifier(InboxWiring(model: model))
    }
}

private struct InboxWiring: ViewModifier {
    let model: AppModel

    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content
            .onOpenURL { model.inbox?.handle(url: $0) }
            .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                if let url = activity.webpageURL { model.inbox?.handle(url: url) }
            }
            .onChange(of: model.session?.token, initial: true) { model.inbox?.sessionChanged() }
            .onChange(of: model.phase, initial: true) { model.inbox?.phaseChanged() }
            .onChange(of: scenePhase) { _, phase in
                if phase == .active { model.inbox?.becameActive() }
            }
            .fullScreenCover(item: gate) { gate in
                InboxLinkGateView(app: model, gate: gate) { model.inbox?.dismissGate() }
            }
    }

    private var gate: Binding<LinkGate?> {
        Binding(
            get: { model.inbox?.gate },
            set: { if $0 == nil { model.inbox?.dismissGate() } }
        )
    }
}
