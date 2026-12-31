import Inbox005
import Observation
import SwiftUI

// Opening an inbox alert from a link or a notification (FR-017, FR-011; Android `InboxLinkGate` and the
// link handling of `MainActivity`). The router only decides; this resolves the alert for the signed-in
// account, switches school and role explicitly (asking first when there is a school open), and hands the
// notice to the shell, which pushes it on its navigation stack (`PendingNotice`). It says the notice is no
// longer available when the school refuses.

extension InboxSchemas.LinkTarget {
    var schoolRoute: SchoolRoute? {
        Self.route(destination: destination?.rawValue, id: destinationId, date: destinationDate, noticeId: noticeId)
    }

    static func route(destination: String?, id destinationId: String?, date destinationDate: String?, noticeId: String?) -> SchoolRoute? {
        switch destination {
        // 064 FR-033: the child's week on the changed lesson.
        case "family_week": destinationId.map { SchoolRoute(.FamilyWeek, id: $0, date: destinationDate) }
        // 064 FR-033: the teacher's own week on the changed lesson.
        case "teacher_week": SchoolRoute(.Week, date: destinationDate)
        case "conversation": destinationId.map { SchoolRoute(.ConversationDetail, id: $0) }
        case "thread": destinationId.map { SchoolRoute(.Inbox, id: $0, relatedId: "thread") }
        case "handover": SchoolRoute(.Inbox, relatedId: "handover")
        case "suggestions": SchoolRoute(.Suggestions)
        case "progress": destinationId.map { SchoolRoute(.StudentProgress, id: $0) }
        case "activity": destinationId.map { SchoolRoute(.Supervision, id: $0) }
        case "activity_office": destinationId.map { SchoolRoute(.Activities, id: $0) }
        case "statement": SchoolRoute(.Statement)
        case "register": destinationId.map { SchoolRoute(.Register, id: $0) }
        case "cover_desk": SchoolRoute(.CoverDesk, date: destinationDate)
        case "office_absence": destinationId.map { SchoolRoute(.OfficeAbsence, id: $0) }
        case "my_absence": destinationId.map { SchoolRoute(.MyAbsence, id: $0) }
        case "family_attendance": destinationId.map { SchoolRoute(.FamilyAttendance, id: $0) }
        case nil: noticeId.map { SchoolRoute(.Inbox, id: $0) }
        default: nil
        }
    }
}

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

/// What an alert opens: a notice (possibly a child-specific item), or a staff alert that has no notice and
/// names a route a feature registers (037 T054).
enum LinkDestination: Equatable {
    case notice(id: String, childItem: Bool)
    case staffAlert(route: String, id: String)
    case web(path: String)

    var id: String {
        switch self {
        case .notice(let id, _), .staffAlert(_, let id): id
        case .web(let path): path
        }
    }
}

@Observable @MainActor
final class LinkGateModel {
    enum State: Equatable {
        case resolving
        /// The alert is for another school or role than the one open: ask before leaving it.
        case confirming(membershipId: String, noticeId: String)
        case switching
        /// The alert's school and role are open: the shell shows the notice.
        case opened(noticeId: String)
        /// The school refuses, or the account no longer holds the role: "no longer available".
        case unavailable(denied: Bool)
        case failed(APIError)
    }

    let id = UUID()
    private(set) var resolvedRoute: SchoolRoute?
    private(set) var state = State.resolving
    /// Called once the alert's membership is open, with the membership and the notice; `childItem` when the
    /// notice is a child-specific item, which opens outside الرسائل (005 FR-033, 037 FR-021).
    @ObservationIgnored var onOpened: (@MainActor (_ membershipId: String, _ noticeId: String, _ childItem: Bool) -> Void)?
    @ObservationIgnored private let locator: String
    @ObservationIgnored private let dispatchId: String?
    @ObservationIgnored private let resolver: any InboxLinkResolving
    @ObservationIgnored private let host: any LinkGateHost
    @ObservationIgnored private var target: (membershipId: String, destination: LinkDestination)?
    /// Called instead of `onOpened` for a staff alert: the membership, its route key and the item's id.
    @ObservationIgnored var onStaffAlert: (@MainActor (_ membershipId: String, _ route: String, _ id: String) -> Void)?
    /// Called for a browser-handoff destination (052 `voice_lesson`).
    @ObservationIgnored var onWebPath: (@MainActor (_ path: String) -> Void)?
    /// The child-specific item's type (038 `presence_request` opens its own page), once resolved.
    @ObservationIgnored private(set) var itemType: String?

    init(locator: String, dispatchId: String? = nil, resolver: any InboxLinkResolving, host: any LinkGateHost, state: State = .resolving) {
        self.locator = locator
        self.dispatchId = dispatchId
        self.resolver = resolver
        self.host = host
        self.state = state
    }

    /// Whether the person must see something before the notice opens: a question or a dead end.
    var blocksShell: Bool {
        switch state {
        case .confirming, .unavailable, .failed: true
        case .resolving, .switching, .opened: false
        }
    }

    /// Asks the school who this alert is for. It records nothing: no access, no receipt (005).
    func resolve() async {
        state = .resolving
        let resolved: InboxSchemas.LinkTarget
        do throws(APIError) {
            resolved = try await resolver.resolve(locator: locator, dispatchId: dispatchId)
        } catch {
            guard !Task.isCancelled else { return }
            if case .problem(let problem) = error, problem.status == 403 || problem.status == 404 {
                state = .unavailable(denied: problem.status == 403)
            } else {
                host.noteFailure(error)
                state = .failed(error)
            }
            return
        }
        guard !Task.isCancelled else { return }
        let destination: LinkDestination
        if let noticeId = resolved.noticeId {
            destination = .notice(id: noticeId, childItem: resolved.childItem != nil)
        } else if let alert = resolved.staffAlert {
            destination = .staffAlert(route: alert.route, id: alert.id)
        } else if resolved.destination?.rawValue == "voice_lesson", let webPath = resolved.webPath {
            destination = .web(path: webPath)
        } else if let route = resolved.schoolRoute {
            destination = .notice(id: route.id ?? "", childItem: false)
        } else {
            state = .unavailable(denied: false)
            return
        }
        resolvedRoute = resolved.schoolRoute
        target = (resolved.membershipId, destination)
        itemType = resolved.childItem?.itemType
        guard host.holds(resolved.membershipId) else {
            state = .unavailable(denied: true)
            return
        }
        if host.openMembershipId == resolved.membershipId {
            opened(resolved.membershipId, destination)
        } else if host.openMembershipId != nil {
            state = .confirming(membershipId: resolved.membershipId, noticeId: destination.id)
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
        guard !Task.isCancelled else { return }
        if host.openMembershipId == target.membershipId {
            opened(target.membershipId, target.destination)
        } else {
            state = .unavailable(denied: true)
        }
    }

    private func opened(_ membershipId: String, _ destination: LinkDestination) {
        // `noticeId` of the states is the id of whatever opens (a staff alert has no notice).
        state = .opened(noticeId: destination.id)
        switch destination {
        case .notice(let id, let childItem): onOpened?(membershipId, id, childItem)
        case .staffAlert(let route, let id): onStaffAlert?(membershipId, route, id)
        case .web(let path): onWebPath?(path)
        }
    }
}

/// What the person sees while an alert is being opened and cannot open yet: the wait, the question
/// before leaving the school open, or why it will not open. Shown over the shell's stack, or full screen
/// when no school is open (the chooser, loading).
struct InboxLinkGateView: View {
    let model: LinkGateModel
    let onClose: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(theme.colors.bg)
            // Over the shell's stack, not a system presentation: VoiceOver reads this and nothing behind it
            // (the shell hides its own content while the gate blocks it).
            .accessibilityAddTraits(.isModal)
    }

    @ViewBuilder private var content: some View {
        switch model.state {
        case .resolving, .switching, .opened:
            InboxPage(pull: false) {
                InboxText(text: l10n.t("inbox-link-account"))
                MbSpinner().frame(maxWidth: .infinity)
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        case .confirming:
            InboxPage(pull: false) {
                InboxText(text: l10n.t("inbox-link-account"))
                MbButton(l10n.t("inbox-alert-open"), size: .wide) { Task { await model.confirm() } }
                InboxButton(l10n.t("action-cancel"), action: onClose)
            }
        case .unavailable:
            InboxPage(pull: false) {
                MbEmptyState(text: l10n.t("inbox-no-longer-available"), icon: "lock")
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        case .failed(let error):
            InboxPage(pull: false) {
                MbBanner(kind: .error, text: error.inboxMessage(l10n), actionLabel: l10n.t("sync-retry")) {
                    Task { await model.resolve() }
                }
                InboxButton(l10n.t("action-close"), action: onClose)
            }
        }
    }
}
