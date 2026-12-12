import Observation
import SwiftUI

/// School pages Inbox, Enquiry, FamilyThread (US2; parity P13 to P15). The inbox's own sub-screens (notice,
/// recipient status, history, compose, settings, alert preferences, office threads) are shown inside the
/// Inbox page, as on Android, so the shell's back button leaves the inbox and the screen's own leads back.
@MainActor
enum InboxPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .Inbox:
            AnyView(InboxPageHost(app: context.app) { env in
                InboxView(env: env, initialNotice: context.route.id, mode: context.route.relatedId, onExit: context.back)
            })
        case .Enquiry:
            AnyView(InboxPageHost(app: context.app) { env in
                EnquiryView(env: env, childId: context.route.id, onBack: context.back) { thread in
                    // The enquiry is sent: its thread replaces it.
                    context.back()
                    context.open(SchoolRoute(.FamilyThread, id: thread))
                }
            })
        case .FamilyThread:
            AnyView(InboxPageHost(app: context.app) { env in
                if let id = context.route.id {
                    ThreadView(env: env, id: id, review: false, initialCanAssign: false, onBack: context.back)
                }
            })
        default:
            nil
        }
    }
}

/// Builds the inbox of the active membership once and hands it to the page. The shell is rebuilt on a
/// context switch, so a page never outlives the membership it was built for.
struct InboxPageHost<Content: View>: View {
    @State private var env: InboxEnv?
    private let content: (InboxEnv) -> Content

    init(app: AppModel, @ViewBuilder content: @escaping (InboxEnv) -> Content) {
        _env = State(initialValue: InboxEnv.make(app: app, push: app.inbox?.push))
        self.content = content
    }

    var body: some View {
        // Every inbox screen has its own top bar and back (Android `InboxPage`): the shell's bar would repeat them.
        if let env { content(env).toolbar(.hidden, for: .navigationBar) }
    }
}

enum InboxRoute: Hashable {
    case list
    case drafts
    case compose(String?)
    case notice(String)
    case history(String)
    case status(String)
    case threads
    case thread(String, review: Bool, canAssign: Bool)
    case preferences
    case settings
}

/// The inbox: its list and every screen reached from it (Android `InboxScreen`).
struct InboxView: View {
    let env: InboxEnv
    /// A notice the inbox was opened for (Home, a link, an alert), shown first.
    let initialNotice: String?
    let onExit: () -> Void

    @State private var route: InboxRoute
    @State private var view = InboxNoticeView.received
    @State private var child: String?
    @State private var threadView = InboxThreadView.mine

    /// `mode` is how a link asks for more than the notice: "status" opens who has not read it, "drafts" the drafts.
    init(env: InboxEnv, initialNotice: String?, mode: String? = nil, onExit: @escaping () -> Void) {
        self.env = env
        self.initialNotice = initialNotice
        self.onExit = onExit
        let first: InboxRoute = switch (mode, initialNotice) {
        case ("status", let id?): .status(id)
        case ("drafts", _): .drafts
        case (_, let id?): .notice(id)
        default: .list
        }
        _route = State(initialValue: first)
    }

    var body: some View {
        screen
            .id(route)
            // The first time the inbox opens is when the system is asked about alerts (FR-016).
            .task { await env.push?.inboxOpened(membershipId: env.membershipId) }
    }

    @ViewBuilder private var screen: some View {
        switch route {
        case .list:
            InboxListView(env: env, view: $view, child: $child, onBack: onExit) { route = $0 }
        case .drafts:
            DraftsView(env: env, onOpen: { route = .compose($0) }, onBack: back)
        case .compose(let id):
            ComposeNoticeView(env: env, routeId: id, onBack: back) { route = .notice($0) }
        case .notice(let id):
            NoticeView(
                env: env, id: id, onBack: back, onHistory: { route = .history(id) }, onStatus: { route = .status(id) },
                onThread: { route = .thread($0, review: false, canAssign: false) }
            )
        case .history(let id):
            NoticeHistoryView(env: env, id: id, onBack: back)
        case .status(let id):
            NoticeStatusView(env: env, id: id, onBack: back)
        case .threads:
            OfficeThreadsView(env: env, view: $threadView, onBack: back) { id, review, canAssign in
                route = .thread(id, review: review, canAssign: canAssign)
            }
        case .thread(let id, let review, let canAssign):
            ThreadView(env: env, id: id, review: review, initialCanAssign: canAssign, onBack: back)
        case .preferences:
            NotificationPreferencesView(env: env, onBack: back)
        case .settings:
            InboxSettingsView(env: env, onBack: back)
        }
    }

    private func back() {
        if let next = Self.destination(from: route, initialNotice: initialNotice) { route = next } else { onExit() }
    }

    /// Where back leads from `route`; nil when it leaves the inbox (a notice opened from outside it
    /// returns to where it came from, not to a list the person never visited).
    nonisolated static func destination(from route: InboxRoute, initialNotice: String?) -> InboxRoute? {
        switch route {
        case .compose: .drafts
        case .notice(let id): id == initialNotice ? nil : .list
        case .history(let id), .status(let id): .notice(id)
        case .thread: .threads
        case .list: nil
        case .drafts, .threads, .preferences, .settings: .list
        }
    }
}

// MARK: List

@Observable @MainActor
private final class NoticeListState {
    var unread = 0
}

private struct InboxListView: View {
    let env: InboxEnv
    @Binding var view: InboxNoticeView
    @Binding var child: String?
    let onBack: () -> Void
    let open: (InboxRoute) -> Void

    @Environment(\.l10n) private var l10n

    private var views: [InboxNoticeView] { InboxNoticeView.allCases.filter { $0 != .sent || env.canCompose } }

    var body: some View {
        InboxPage(title: l10n.t("inbox-title"), onBack: onBack) {
            InboxButton(l10n.t("inbox-threads")) { open(.threads) }
            InboxButton(l10n.t("inbox-alert-preferences")) { open(.preferences) }
            if env.canEditSettings { InboxButton(l10n.t("inbox-settings")) { open(.settings) } }
            if env.canCompose { InboxButton(l10n.t("inbox-drafts")) { open(.drafts) } }
            if env.role == "guardian" { GuardianFilter(env: env, child: $child) }
            VStack(spacing: 0) {
                ForEach(views, id: \.self) { choice in
                    InboxChoice(label: l10n.t(choice.titleKey), selected: view == choice) { view = choice }
                }
            }
            NoticeList(env: env, view: view, child: view == .sent ? nil : child) { open(.notice($0)) }
                .id(NoticeListKey(view: view, child: child))
        }
    }
}

private struct NoticeListKey: Hashable {
    var view: InboxNoticeView
    var child: String?
}

private struct GuardianFilter: View {
    let env: InboxEnv
    @Binding var child: String?
    @Environment(\.l10n) private var l10n

    var body: some View {
        InboxLoad(env: env, fetch: { try await env.service.children() }) { children, _ in
            if !children.isEmpty {
                InboxHeading(text: l10n.t("inbox-filter-child"))
                VStack(spacing: 0) {
                    InboxChoice(label: l10n.t("inbox-all-children"), selected: child == nil) { child = nil }
                    ForEach(children) { option in
                        InboxChoice(label: option.name, selected: child == option.id) { child = option.id }
                    }
                }
            }
        }
    }
}

private struct NoticeList: View {
    let env: InboxEnv
    let view: InboxNoticeView
    let open: (String) -> Void

    @State private var pager: InboxPager<InboxSchemas.NoticeItem>
    @State private var state: NoticeListState
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(env: InboxEnv, view: InboxNoticeView, child: String?, open: @escaping (String) -> Void) {
        self.env = env
        self.view = view
        self.open = open
        let state = NoticeListState()
        _state = State(initialValue: state)
        _pager = State(initialValue: InboxPager(
            actions: InboxActions(onFailure: env.onFailure), identity: { $0.id }
        ) { cursor in
            let page = try await env.service.notices(view: view, childId: child, cursor: cursor)
            if cursor == nil { state.unread = page.unreadCount }
            return (page.items, page.nextCursor)
        })
    }

    var body: some View {
        let clock = InboxClock(zone: env.timezone, language: l10n.language, digits: digits)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await pager.reload() } })
            if pager.loaded {
                if view == .received { InboxText(text: digits.format(l10n.t("inbox-unread", state.unread))) }
                if pager.items.isEmpty { InboxText(text: l10n.t("inbox-no-notices")) }
                VStack(spacing: 0) {
                    ForEach(pager.items, id: \.id) { item in
                        MbNoticeItem(notice: noticeData(item, clock: clock), unreadLabel: l10n.t("inbox-not-opened")) {
                            open(item.id)
                        }
                        .accessibilityIdentifier("inbox.notice")
                    }
                }
                InboxMoreButton(pager: pager)
            }
        }
        .task { await pager.reload() }
    }

    /// The row: "Important" and "Pinned" are chips of their own in `MbNoticeItem`, so only the other
    /// badges (corrected, reminded, archived) join the class labels.
    private func noticeData(_ item: InboxSchemas.NoticeItem, clock: InboxClock) -> MbNoticeData {
        var chips = item.classLabels
        if item.correctedAt != nil { chips.append(l10n.t("inbox-corrected")) }
        if item.lastRemindedAt != nil { chips.append(l10n.t("inbox-reminded")) }
        if item.archived { chips.append(l10n.t("inbox-archived")) }
        return MbNoticeData(
            id: item.id, sender: item.attribution.label, title: item.summary, time: clock.string(item.publishedAt),
            chips: chips, unread: view == .received && item.state == .notOpened,
            important: item.flags.important, pinned: item.pinned == true
        )
    }
}
