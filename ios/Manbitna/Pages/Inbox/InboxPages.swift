import Observation
import SwiftUI

/// School pages Inbox, Enquiry, FamilyThread (US2; parity P13 to P15). The inbox's own sub-screens (notice,
/// recipient status, history, compose, settings, alert preferences, office threads) are shown inside the
/// Inbox page, as on Android, so the shell's back button leaves the inbox and the screen's own leads back.
@MainActor
enum InboxPages: PageArea {
    /// The inbox of a bottom bar is a tab: it has no back.
    private static func isTab(_ context: PageContext) -> Bool {
        ["teacher", "guardian", "student"].contains(context.app.access?.role)
            && context.route.id == nil && context.route.relatedId == nil
    }

    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .Inbox:
            AnyView(InboxPageHost(app: context.app, showsBar: !isTab(context)) { env in
                InboxView(
                    env: env, route: context.route, suggestions: context.app.access?.allows(.Suggestions) ?? false,
                    onOpen: context.open, onExit: context.back
                )
            })
        case .ChildItem where context.route.relatedId == BehaviourFamily.itemType:
            // 040 behaviour notes: the note's own renderer; acknowledging and replying stay the item's (005).
            AnyView(InboxPageHost(app: context.app) { env in
                if let id = context.route.id {
                    FamilyNoteView(
                        env: env, service: BehaviourService(api: context.app.api, membershipId: env.membershipId), noticeId: id,
                        monthNames: context.app.context?.school.monthNames,
                        onThread: { context.open(SchoolRoute(.FamilyThread, id: $0)) }
                    )
                }
            })
        case .ChildItem:
            // The notice detail like any notice (acknowledge, private reply), but a page of its own over Home.
            AnyView(InboxPageHost(app: context.app) { env in
                InboxView(
                    env: env, route: SchoolRoute(.Inbox, id: context.route.id), suggestions: false,
                    onOpen: context.open, onExit: context.back
                )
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
    private let showsBar: Bool

    init(app: AppModel, showsBar: Bool = true, @ViewBuilder content: @escaping (InboxEnv) -> Content) {
        self.showsBar = showsBar
        _env = State(initialValue: InboxEnv.make(app: app, push: app.inbox?.push))
        self.content = content
    }

    var body: some View {
        // Every inbox screen is a page of the shell's stack with the standard bar and its back (so the edge swipe works);
        // the inbox of a bottom bar is a tab, with no back.
        if let env { content(env).toolbar(showsBar ? .visible : .hidden, for: .navigationBar) }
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
    case suggestions
}

/// The inbox: its list and every screen reached from it (Android `InboxScreen`). Each screen is a page of the shell's
/// stack, so back and the edge swipe are the navigation controller's.
struct InboxView: View {
    let env: InboxEnv
    let route: InboxRoute
    let suggestions: Bool
    let onOpen: (SchoolRoute) -> Void
    let onExit: () -> Void

    @State private var view = InboxNoticeView.received
    @State private var child: String?
    @State private var threadView = InboxThreadView.mine

    init(
        env: InboxEnv, route: SchoolRoute, suggestions: Bool = false,
        onOpen: @escaping (SchoolRoute) -> Void, onExit: @escaping () -> Void
    ) {
        self.env = env
        self.route = InboxRoute(route)
        self.suggestions = suggestions
        self.onOpen = onOpen
        self.onExit = onExit
    }

    var body: some View {
        screen
            // The first time the inbox opens is when the system is asked about alerts (FR-016).
            .task { await env.push?.inboxOpened(membershipId: env.membershipId) }
    }

    private func go(_ next: InboxRoute) { onOpen(next.schoolRoute) }

    @ViewBuilder private var screen: some View {
        switch route {
        case .list:
            InboxListView(env: env, view: $view, child: $child, suggestions: suggestions, onBack: onExit) { go($0) }
                .toolbar {
                    // A plain link in the header, not the system's floating circle.
                    if #available(iOS 26.0, *) {
                        ToolbarItem(placement: .topBarTrailing) { InboxOptionsMenu(env: env) { go($0) } }
                            .sharedBackgroundVisibility(.hidden)
                    } else {
                        ToolbarItem(placement: .topBarTrailing) { InboxOptionsMenu(env: env) { go($0) } }
                    }
                }
        case .drafts:
            DraftsView(env: env, onOpen: { go(.compose($0)) }, onBack: onExit)
        case .compose(let id):
            ComposeNoticeView(env: env, routeId: id, onBack: onExit) { sent in
                onExit()
                go(.notice(sent))
            }
        case .notice(let id):
            NoticeView(
                env: env, id: id, onBack: onExit, onHistory: { go(.history(id)) }, onStatus: { go(.status(id)) },
                onThread: { go(.thread($0, review: false, canAssign: false)) }
            )
        case .history(let id):
            NoticeHistoryView(env: env, id: id, onBack: onExit)
        case .status(let id):
            NoticeStatusView(env: env, id: id, onBack: onExit)
        case .threads:
            OfficeThreadsView(env: env, view: $threadView, onBack: onExit) { id, review, canAssign in
                go(.thread(id, review: review, canAssign: canAssign))
            }
        case .thread(let id, let review, let canAssign):
            ThreadView(env: env, id: id, review: review, initialCanAssign: canAssign, onBack: onExit)
        case .preferences:
            NotificationPreferencesView(env: env, onBack: onExit)
        case .settings:
            InboxSettingsView(env: env, onBack: onExit)
        case .suggestions:
            EmptyView()
        }
    }
}

extension InboxRoute {
    /// The inbox screen a page of the stack shows: `relatedId` names the screen, `id` its notice or thread.
    init(_ route: SchoolRoute) {
        switch (route.relatedId, route.id) {
        case ("status", let id?): self = .status(id)
        case ("history", let id?): self = .history(id)
        case ("drafts", _): self = .drafts
        case ("compose", let id): self = .compose(id)
        case ("threads", _): self = .threads
        case ("preferences", _): self = .preferences
        case ("settings", _): self = .settings
        case (let kind?, let id?) where kind.hasPrefix("thread"):
            self = .thread(id, review: kind.contains("review"), canAssign: kind.contains("assign"))
        case (_, let id?): self = .notice(id)
        default: self = .list
        }
    }

    var schoolRoute: SchoolRoute {
        switch self {
        case .list: SchoolRoute(.Inbox)
        case .drafts: SchoolRoute(.Inbox, relatedId: "drafts")
        case .compose(let id): SchoolRoute(.Inbox, id: id, relatedId: "compose")
        case .notice(let id): SchoolRoute(.Inbox, id: id)
        case .history(let id): SchoolRoute(.Inbox, id: id, relatedId: "history")
        case .status(let id): SchoolRoute(.Inbox, id: id, relatedId: "status")
        case .threads: SchoolRoute(.Inbox, relatedId: "threads")
        case .thread(let id, let review, let canAssign):
            SchoolRoute(.Inbox, id: id, relatedId: "thread" + (review ? "-review" : "") + (canAssign ? "-assign" : ""))
        case .preferences: SchoolRoute(.Inbox, relatedId: "preferences")
        case .settings: SchoolRoute(.Inbox, relatedId: "settings")
        case .suggestions: SchoolRoute(.Suggestions)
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
    let suggestions: Bool
    let onBack: () -> Void
    let open: (InboxRoute) -> Void

    @Environment(\.l10n) private var l10n
    /// The notice and the composer open over the list and close back onto it (028 M06, M07).
    @State private var sheet: ListSheet?
    /// Bumped when a sheet closes, so the folder shows what it changed.
    @State private var refresh = 0

    private enum ListSheet: Identifiable, Hashable {
        case notice(String)
        case compose(String?)

        var id: String {
            switch self {
            case .notice(let id): "notice-\(id)"
            case .compose(let id): "compose-\(id ?? "new")"
            }
        }
    }

    /// The folders of M06: drafts are one of them, so they open in place.
    private var folders: [MbOption] {
        var all = [MbOption(id: "received", label: l10n.t("inbox-received"))]
        if env.canCompose {
            all += [MbOption(id: "sent", label: l10n.t("inbox-sent")), MbOption(id: "drafts", label: l10n.t("inbox-drafts"))]
        }
        return all + [MbOption(id: "archived", label: l10n.t("inbox-archive"))]
    }

    var body: some View {
        list.sheet(item: $sheet, onDismiss: { refresh += 1 }) { item in
            InboxSheetFrame(onClose: { sheet = nil }) { sheetContent(item) }
        }
    }

    private var list: some View {
        InboxPage(onBack: onBack) {
            // Only the entry: nothing of the box itself is read outside it (FR-029), and the folder below stays as it is.
            if suggestions {
                MbListCard {
                    MbListRow(
                        primary: l10n.t("suggestions-title"), showDivider: false,
                        onTap: { open(.suggestions) },
                        leading: { MbIconTile(icon: "message-circle") }, trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("inbox.suggestions")
                }
            }
            MbSectionHeader(
                text: l10n.t("inbox-announcements"),
                actionLabel: env.canCompose ? l10n.t("inbox-new-announcement") : nil, onAction: { sheet = .compose(nil) }
            )
            .padding(.horizontal, -Tokens.Space.s4)
            if env.role == "guardian" { GuardianFilter(env: env, child: $child) }
            MbSegmented(options: folders, selectedId: showsDrafts ? "drafts" : view.rawValue) { id in
                drafts = id == "drafts"
                if let choice = InboxNoticeView(rawValue: id) { view = choice }
            }
            if showsDrafts {
                DraftsList(env: env) { sheet = .compose($0) }.id(refresh)
            } else {
                NoticeList(env: env, view: view, child: view == .sent ? nil : child) { sheet = .notice($0) }
                    .id(NoticeListKey(view: view, child: child, refresh: refresh))
            }
            MbListCard {
                MbListRow(
                    primary: l10n.t("inbox-threads"), showDivider: false, onTap: { open(.threads) },
                    leading: { MbIconTile(icon: "message-circle") }, trailing: { MbChevron() }
                )
                .accessibilityIdentifier("inbox.threads")
            }
        }
    }

    @State private var drafts = false

    @ViewBuilder private func sheetContent(_ item: ListSheet) -> some View {
        switch item {
        case .notice(let id):
            NoticeView(
                env: env, id: id, onBack: { sheet = nil },
                onHistory: { sheet = nil; open(.history(id)) }, onStatus: { sheet = nil; open(.status(id)) },
                onThread: { thread in sheet = nil; open(.thread(thread, review: false, canAssign: false)) }
            )
        case .compose(let id):
            ComposeNoticeView(env: env, routeId: id, onBack: { sheet = nil }) { sent in sheet = .notice(sent) }
        }
    }
    private var showsDrafts: Bool { drafts && env.canCompose }
}

/// خيارات: alert preferences, and the inbox settings for whoever may edit them.
private struct InboxOptionsMenu: View {
    let env: InboxEnv
    let open: (InboxRoute) -> Void
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Menu {
            Button(l10n.t("inbox-alert-preferences")) { open(.preferences) }
            if env.canEditSettings { Button(l10n.t("inbox-settings")) { open(.settings) } }
        } label: {
            Text(verbatim: l10n.t("inbox-options")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.mainText)
                .frame(minHeight: Tokens.Size.touchTarget)
        }
        .accessibilityIdentifier("inbox.options")
    }
}

private struct NoticeListKey: Hashable {
    var view: InboxNoticeView
    var child: String?
    var refresh = 0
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
