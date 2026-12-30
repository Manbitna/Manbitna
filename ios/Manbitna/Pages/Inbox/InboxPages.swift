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

    private static func isList(_ context: PageContext) -> Bool {
        context.route.id == nil && context.route.relatedId == nil
    }

    static func view(_ context: PageContext) -> AnyView? {
        switch context.route.page {
        case .Inbox:
            // The list draws its own header under the Messages segments (Android `InboxScreen`); its sub-screens keep the bar.
            // صندوق الاقتراحات is a segment above, so the list repeats no entry to it (028 FR-029).
            AnyView(InboxPageHost(app: context.app, showsBar: !isTab(context) && !isList(context)) { env in
                InboxView(
                    env: env, route: context.route, onOpen: context.open, onExit: context.back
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
        // 047: an invitation is drawn by `ActivitiesPages`.
        case .ChildItem where context.route.relatedId == ActivityInvitation.itemType:
            nil
        case .ChildItem:
            // The notice detail like any notice (acknowledge, private reply), but a page of its own over Home.
            AnyView(InboxPageHost(app: context.app) { env in
                InboxView(
                    env: env, route: SchoolRoute(.Inbox, id: context.route.id),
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
                    ThreadView(env: env, id: id, review: false, initialCanAssign: false, onBack: context.back) { notice in
                        context.open(SchoolRoute(env.role == "guardian" ? .ChildItem : .Inbox, id: notice))
                    }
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
    /// 044: a new notice addressed from Spotlight.
    let prefill: [String: String]
    let onOpen: (SchoolRoute) -> Void
    let onExit: () -> Void

    @Environment(\.l10n) private var l10n
    // Kept with the tab, so the list comes back on the folder it was left on (028 FR-036).
    @MbKept("inbox.view") private var view = InboxNoticeView.received
    private let handover: Bool

    init(
        env: InboxEnv, route: SchoolRoute,
        onOpen: @escaping (SchoolRoute) -> Void, onExit: @escaping () -> Void
    ) {
        self.env = env
        self.route = InboxRoute(route)
        prefill = route.prefill
        handover = route.relatedId == "handover"
        self.onOpen = onOpen
        self.onExit = onExit
    }

    var body: some View {
        screen
    }

    private func go(_ next: InboxRoute) { onOpen(next.schoolRoute) }

    @ViewBuilder private var screen: some View {
        switch route {
        case .list:
            InboxListView(
                env: env, view: $view, verify: { onOpen(SchoolRoute(.Students, prefill: ["attention": "unverified_link"])) },
                onOpenCoverDesk: { onOpen(SchoolRoute(.CoverDesk, date: $0)) }
            ) { go($0) }
        case .drafts:
            DraftsView(env: env, onOpen: { go(.compose($0)) })
        case .compose(let id):
            ComposeNoticeView(
                env: env, routeId: id, initial: NoticeDraftContent.spotlight(prefill), onBack: onExit,
                onVerify: { onOpen(SchoolRoute(.Students, prefill: ["attention": "unverified_link"])) }
            ) { sent in
                onExit()
                go(.notice(sent))
            }
        case .notice(let id):
            NoticeView(
                env: env, id: id, onBack: onExit, onHistory: { go(.history(id)) }, onStatus: { go(.status(id)) },
                onThread: { go(.thread($0, review: false, canAssign: false)) }, onOpenCoverDesk: { onOpen(SchoolRoute(.CoverDesk, date: $0)) }
            )
        case .history(let id):
            NoticeHistoryView(env: env, id: id, onBack: onExit)
        case .status(let id):
            NoticeStatusView(env: env, id: id, onBack: onExit)
        case .threads:
            OfficeThreadsView(env: env, startView: handover ? OfficeThreadsView.handover : nil) { id, review, canAssign in
                go(.thread(id, review: review, canAssign: canAssign))
            }
        case .thread(let id, let review, let canAssign):
            ThreadView(env: env, id: id, review: review, initialCanAssign: canAssign, onBack: onExit, onNotice: { noticeId in
                if env.role == "guardian" { onOpen(SchoolRoute(.ChildItem, id: noticeId)) }
                else { go(.notice(noticeId)) }
            })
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
        case ("threads", _), ("handover", _): self = .threads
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

private struct InboxListView: View {
    let env: InboxEnv
    @Binding var view: InboxNoticeView
    /// The pupils with a guardian nobody verified (FR-037).
    let verify: () -> Void
    let onOpenCoverDesk: (_ date: String) -> Void
    let open: (InboxRoute) -> Void

    @Environment(\.l10n) private var l10n
    /// The notice and the composer open over the list and close back onto it (028 M06, M07).
    @State private var sheet: ListSheet?
    /// Bumped when a sheet closes after a change of the app's own, so the folder shows what it changed.
    @State private var refresh = 0
    @State private var revisionAtOpen = 0
    @State private var choosingFolder = false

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
        // 054 FR-016: private threads are in the conversation list; a student has none, so keeps them here.
        if env.role == "student" { all.append(MbOption(id: "threads", label: l10n.t("inbox-threads"))) }
        return all
    }

    private var folder: String { showsDrafts ? "drafts" : view.rawValue }

    private func choose(_ id: String) {
        choosingFolder = false
        if id == "threads" { open(.threads); return }
        drafts = id == "drafts"
        if let choice = InboxNoticeView(rawValue: id) { view = choice }
    }

    /// FR-041: the office mostly writes; its announcements open on what was sent when nothing was received.
    private func startFolder() async {
        guard !started else { return }
        if env.office, let page = try? await env.service.notices(view: .received, childId: nil, cursor: nil), page.items.isEmpty { view = .sent }
        started = true
    }

    var body: some View {
        list.sheet(item: $sheet, onDismiss: { if DataRevision.current != revisionAtOpen { refresh += 1 } }) { item in
            InboxSheetFrame(onClose: { sheet = nil }) { sheetContent(item) }.mbSheetRoot()
        }
        .onChange(of: sheet) { old, new in if old == nil, new != nil { revisionAtOpen = DataRevision.current } }
        .task { await startFolder() }
        .mbBottomSheet(isPresented: $choosingFolder, title: l10n.t("nav-messages")) {
            MbListCard {
                ForEach(folders) { choice in
                    MbListRow(
                        primary: choice.label, selected: choice.id == folder, showDivider: choice.id != folders.last?.id,
                        onTap: { choose(choice.id) },
                        leading: { MbIconTile(icon: ["sent": "send", "drafts": "pencil", "threads": "mail"][choice.id] ?? "inbox") },
                        trailing: { EmptyView() }
                    )
                }
            }
            .padding(Tokens.Space.s4)
        }
    }

    private var list: some View {
        VStack(spacing: 0) {
            // One row of tabs (DESIGN.md): the folders are a menu on the title they change.
            let folders = folders
            MessagesBar(
                folder: folders.count > 1 ? folders.first { $0.id == folder }?.label : nil,
                onFolder: folders.count > 1 ? { choosingFolder = true } : nil
            ) {
                // Alert preferences live in حسابي (028 FR-032), so the gear is the inbox settings, for editors only.
                if env.canEditSettings {
                    MbIconButton(icon: "settings", label: l10n.t("inbox-settings")) { open(.settings) }
                        .accessibilityIdentifier("inbox.settings")
                }
                if env.canCompose {
                    MbIconButton(icon: "plus", label: l10n.t("inbox-new-notice")) { sheet = .compose(nil) }
                        .accessibilityIdentifier("messages.create")
                }
            }
            MbHairline()
            if env.office && !started {
                MbSkeleton(rows: 4).padding(Tokens.Space.s4)
                Spacer(minLength: 0)
            } else if showsDrafts {
                // The data view scrolls by itself.
                DraftsList(env: env, refresh: refresh) { sheet = .compose($0) }
            } else {
                // The received notices come with their own views, the archive among them (046).
                RowsView(
                    source: env.queue, path: "notices", printPath: "/inbox/notices/print", title: l10n.t("inbox-title"),
                    emptyText: l10n.t("inbox-no-notices"), startView: view == .sent ? "sent" : nil, refresh: refresh,
                    onOpen: { sheet = .notice($0) }
                )
                .id(view)
            }
        }
    }

    @MbKept("inbox.drafts") private var drafts = false
    @MbKept("inbox.started") private var started = false

    @ViewBuilder private func sheetContent(_ item: ListSheet) -> some View {
        switch item {
        case .notice(let id):
            NoticeView(
                env: env, id: id, onBack: { sheet = nil },
                onHistory: { sheet = nil; open(.history(id)) }, onStatus: { sheet = nil; open(.status(id)) },
                onThread: { thread in sheet = nil; open(.thread(thread, review: false, canAssign: false)) },
                onOpenCoverDesk: { sheet = nil; onOpenCoverDesk($0) }
            )
        case .compose(let id):
            ComposeNoticeView(
                env: env, routeId: id, onBack: { sheet = nil },
                onVerify: { sheet = nil; verify() }, onKept: { refresh += 1 }
            ) { _ in
                // The list shows it, and the message that says to how many is not hidden by another sheet (FR-040).
                sheet = nil
                choose("sent")
            }
        }
    }
    private var showsDrafts: Bool { drafts && env.canCompose }
}
