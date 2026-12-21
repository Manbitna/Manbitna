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

/// A notice an alert opened, for the shell of its membership to push on its navigation stack.
struct PendingNotice: Equatable {
    let membershipId: String
    let noticeId: String
    var resolvedRoute: SchoolRoute? = nil

    /// `navigation` with the notice on top; nil when the role may not open the inbox (the school would
    /// refuse it as well; the shell then says the notice is no longer available).
    func opening(in navigation: SchoolNavigation, access: SchoolAccess) -> SchoolNavigation? {
        let route = resolvedRoute ?? SchoolRoute(.Inbox, id: noticeId)
        return access.allows(route.page) ? navigation.push(route) : nil
    }
}

/// One per app. Follows the session (registrations, drafts, delivered alerts), receives links and
/// notification taps, and opens an alert through `LinkGateModel`.
@Observable @MainActor
final class InboxCoordinator {
    /// The current session's device registrations; nil when signed out.
    private(set) var push: PushRegistrations?
    /// The alert being opened. While it needs the person (a question, a dead end) or no school is open it
    /// shows over the screen; once its school and role are open the notice goes to `pending`.
    private(set) var link: LinkGateModel?
    /// The notice the open school's shell pushes on its stack.
    private(set) var pending: PendingNotice?

    @ObservationIgnored private let app: AppModel
    @ObservationIgnored private let hub: NotificationHub
    @ObservationIgnored private let links: LinkRouter
    @ObservationIgnored private let openExternally: @MainActor (URL) -> Void
    @ObservationIgnored private var sessionToken: String?
    @ObservationIgnored private var renewedFor: String?
    /// An alert that came while nobody was signed in, or the app was still reading the school's answer.
    @ObservationIgnored private var waiting: String?
    @ObservationIgnored private var lastLink: (url: URL, at: Date)?
    @ObservationIgnored private var linkTask: Task<Void, Never>?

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
            dismissLink()
            pending = nil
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
            open(locator: locator)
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
                open(locator: locator)
            } else {
                waiting = locator
            }
        case .external:
            break
        }
    }

    /// Resolves the alert for the signed-in account; each new link or tap replaces the one before.
    private func open(locator: String) {
        linkTask?.cancel()
        pending = nil
        let model = LinkGateModel(locator: locator, resolver: LiveInboxLinkResolver(api: app.api), host: app)
        model.onOpened = { [weak self, weak model] membershipId, noticeId in
            guard let self, let model, link === model else { return }
            link = nil
            pending = PendingNotice(membershipId: membershipId, noticeId: noticeId, resolvedRoute: model.resolvedRoute)
        }
        link = model
        linkTask = Task { await model.resolve() }
    }

    func dismissLink() {
        linkTask?.cancel()
        linkTask = nil
        link = nil
    }

    /// The shell took the pending notice, or could not show it.
    func consumePending(unavailable: Bool) {
        guard pending != nil else { return }
        pending = nil
        if unavailable {
            link = LinkGateModel(
                locator: "", resolver: LiveInboxLinkResolver(api: app.api), host: app, state: .unavailable(denied: true)
            )
        }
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
            .fullScreenCover(isPresented: coversScreen) {
                if let link = model.inbox?.link { InboxLinkGateView(model: link) { model.inbox?.dismissLink() } }
            }
    }

    /// Only outside a school (the chooser, loading) is there no shell to show the alert in; inside one,
    /// the shell shows what the person must see and pushes the notice on its own stack.
    private var coversScreen: Binding<Bool> {
        Binding(
            get: { model.inbox?.link != nil && model.phase != .inSchool },
            set: { if !$0 { model.inbox?.dismissLink() } }
        )
    }
}
