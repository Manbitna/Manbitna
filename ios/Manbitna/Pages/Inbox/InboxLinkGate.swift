import Inbox005
import Observation
import SwiftUI

// Opening an inbox alert from a link or a notification (FR-017, FR-011; Android `InboxLinkGate` and the
// link handling of `MainActivity`). The router only decides; this resolves the alert for the signed-in
// account, switches school and role explicitly (asking first when there is a school open), and shows the
// notice, or says it is no longer available when the school refuses.

/// What the link gate needs from the app, so it can be tested without one.
@MainActor
protocol LinkGateHost: AnyObject {
    /// The membership of the school page open now; nil outside a school (the chooser, loading).
    var openMembershipId: String? { get }
    /// Whether the signed-in account holds this role.
    func holds(_ membershipId: String) -> Bool
    func switchContext(to membershipId: String) async
    func noteFailure(_ error: APIError)
}

extension AppModel: LinkGateHost {
    var openMembershipId: String? { phase == .inSchool ? context?.membershipId : nil }

    func holds(_ membershipId: String) -> Bool { memberships.contains { $0.id == membershipId } }
}

@Observable @MainActor
final class LinkGateModel {
    enum State: Equatable {
        case resolving
        /// The alert is for another school or role than the one open: ask before leaving it.
        case confirming(membershipId: String, noticeId: String)
        case switching
        /// The notice is on screen in this membership.
        case opened(noticeId: String)
        /// The school refuses, or the account no longer holds the role: "no longer available".
        case unavailable(denied: Bool)
        case failed(APIError)
    }

    private(set) var state = State.resolving
    @ObservationIgnored private let locator: String
    @ObservationIgnored private let resolver: any InboxLinkResolving
    @ObservationIgnored private let host: any LinkGateHost
    @ObservationIgnored private var target: (membershipId: String, noticeId: String)?

    init(locator: String, resolver: any InboxLinkResolving, host: any LinkGateHost) {
        self.locator = locator
        self.resolver = resolver
        self.host = host
    }

    /// Asks the school who this alert is for. It records nothing: no access, no receipt (005).
    func resolve() async {
        state = .resolving
        let resolved: InboxSchemas.LinkTarget
        do throws(APIError) {
            resolved = try await resolver.resolve(locator: locator)
        } catch {
            if case .problem(let problem) = error, problem.status == 403 || problem.status == 404 {
                state = .unavailable(denied: problem.status == 403)
            } else {
                host.noteFailure(error)
                state = .failed(error)
            }
            return
        }
        target = (resolved.membershipId, resolved.noticeId)
        guard host.holds(resolved.membershipId) else {
            state = .unavailable(denied: true)
            return
        }
        if host.openMembershipId == resolved.membershipId {
            state = .opened(noticeId: resolved.noticeId)
        } else if host.openMembershipId != nil {
            state = .confirming(membershipId: resolved.membershipId, noticeId: resolved.noticeId)
        } else {
            await switchAndOpen()
        }
    }

    /// The person agreed to leave what they were doing for the alert's school and role.
    func confirm() async {
        guard case .confirming = state else { return }
        await switchAndOpen()
    }

    private func switchAndOpen() async {
        guard let target else { return }
        state = .switching
        await host.switchContext(to: target.membershipId)
        state = host.openMembershipId == target.membershipId
            ? .opened(noticeId: target.noticeId) : .unavailable(denied: true)
    }
}

/// An alert being opened; each new link or tap replaces the one before.
struct LinkGate: Identifiable, Equatable {
    let id = UUID()
    let locator: String
}

struct InboxLinkGateView: View {
    let app: AppModel
    let gate: LinkGate
    let onClose: () -> Void

    @State private var model: LinkGateModel
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(app: AppModel, gate: LinkGate, onClose: @escaping () -> Void) {
        self.app = app
        self.gate = gate
        self.onClose = onClose
        _model = State(initialValue: LinkGateModel(locator: gate.locator, resolver: LiveInboxLinkResolver(api: app.api), host: app))
    }

    var body: some View {
        VStack(spacing: 0) {
            if case .opened = model.state { schoolBanner }
            content
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(theme.colors.bg)
        .task { await model.resolve() }
    }

    /// The school and role the notice is shown in, so a switch is never silent.
    private var schoolBanner: some View {
        let context = app.context
        return MbBanner(
            kind: .info,
            text: [
                context?.school.name,
                context.map { roleAndPerson(role: $0.role, person: app.personName, formOfAddress: app.formOfAddress, l10n) },
            ].compactMap { $0 }.joined(separator: " · ")
        )
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.top, Tokens.Space.s2)
    }

    @ViewBuilder private var content: some View {
        switch model.state {
        case .opened(let noticeId):
            InboxPageHost(app: app) { env in
                InboxView(env: env, initialNotice: noticeId, onExit: onClose)
            }
        case .resolving, .switching:
            InboxPage {
                InboxText(text: l10n.t("inbox-link-account"))
                MbSpinner().frame(maxWidth: .infinity)
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        case .confirming:
            InboxPage {
                InboxText(text: l10n.t("inbox-link-account"))
                MbButton(l10n.t("inbox-alert-open"), size: .wide) { Task { await model.confirm() } }
                InboxButton(l10n.t("action-cancel"), action: onClose)
            }
        case .unavailable(let denied):
            InboxPage {
                MbEmptyState(
                    text: l10n.t(denied ? "android-failure-denied" : "not-found-title"),
                    detail: denied ? nil : l10n.t("not-found-body"), icon: "lock"
                )
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        case .failed(let error):
            InboxPage {
                MbBanner(kind: .error, text: error.inboxMessage(l10n), actionLabel: l10n.t("sync-retry")) {
                    Task { await model.resolve() }
                }
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        }
    }
}
