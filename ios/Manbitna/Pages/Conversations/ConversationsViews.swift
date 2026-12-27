import SwiftUI
import Conversations031

@MainActor
enum ConversationsPages: PageArea {
    static func view(_ context: PageContext) -> AnyView? {
        guard let active = context.app.context else { return nil }
        let service = LiveConversationsService(
            api: context.app.api,
            membershipId: active.membershipId
        )
        switch context.route.page {
        case .Conversations:
            return AnyView(ConversationsListView(
                service: service,
                schoolId: active.schoolId,
                role: active.role,
                onOpen: { id in context.open(SchoolRoute(.ConversationDetail, id: id)) },
                // 054: an older thread opens where it always did; staff in the inbox page, families on its own.
                onOpenThread: { id, handover in
                    if ["guardian", "student"].contains(active.role) { context.open(SchoolRoute(.FamilyThread, id: id)) }
                    else if handover { context.open(SchoolRoute(.Inbox, relatedId: "handover")) }
                    else { context.open(SchoolRoute(.Inbox, id: id, relatedId: "thread")) }
                },
                // 031 FR-012: the roles that write 005 notices open its existing composer.
                onNewNotice: ["director", "administrator", "teacher"].contains(active.role)
                    ? { discussion in
                        context.open(SchoolRoute(.Inbox, relatedId: "compose", prefill: discussion ? ["discussion": "1"] : [:]))
                    } : nil
            ))
        case .ConversationDetail:
            guard let convId = context.route.id else { return nil }
            return AnyView(ConversationDetailView(
                service: service,
                schoolId: active.schoolId,
                role: active.role,
                conversationId: convId,
                onProfile: { context.open(SchoolRoute($0 ? .StaffDetail : .GuardianRecord, id: $1)) }
            ))
        default:
            return nil
        }
    }
}

// MARK: - List screen

private struct ConversationsListView: View {
    // Kept with the Messages tab (028 FR-036).
    @MbKept private var model: ConversationsModel
    @MbKept("conversations.query") private var query = ""
    @State private var showCreateRoom = false
    @State private var showSettings = false
    @State private var showRecipients = false
    @State private var showReports = false
    @State private var showFilters = false
    let onOpen: (String) -> Void
    let onOpenThread: (String, Bool) -> Void
    let onNewNotice: ((Bool) -> Void)?

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.layoutDirection) private var direction

    init(
        service: any ConversationsService, schoolId: String, role: String,
        onOpen: @escaping (String) -> Void, onOpenThread: @escaping (String, Bool) -> Void,
        onNewNotice: ((Bool) -> Void)?
    ) {
        _model = MbKept(wrappedValue: ConversationsModel(service: service, schoolId: schoolId, role: role), "conversations")
        self.onOpen = onOpen
        self.onOpenThread = onOpenThread
        self.onNewNotice = onNewNotice
    }

    /// 031 FR-012: a group needs the right to create rooms and group chat switched on (FR-011).
    private var canCreateGroup: Bool {
        model.options?.canCreateRoom == true && model.settings?.groupChatEnabled != false
    }

    private var discussionsOn: Bool { model.settings?.noticeDiscussionsEnabled != false }

    /// Runs `next` once the recipients sheet has gone.
    private func leaveRecipients(_ next: @escaping () -> Void) {
        showRecipients = false
        Task { try? await Task.sleep(nanoseconds: 350_000_000); next() }
    }

    @ViewBuilder private var createRows: some View {
        if canCreateGroup || onNewNotice != nil {
            MbListCard {
                if canCreateGroup {
                    MbListRow(
                        primary: l10n.t("conversations-new-group"), secondary: l10n.t("conversations-new-group-hint"),
                        showDivider: onNewNotice != nil,
                        onTap: { leaveRecipients { showCreateRoom = true } },
                        leading: { MbIconTile(icon: "users") }, trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("conversations.new.group")
                }
                if onNewNotice != nil {
                    MbListRow(
                        primary: l10n.t("conversations-new-notice"), secondary: l10n.t("conversations-new-notice-hint"),
                        onTap: { leaveRecipients { onNewNotice?(false) } },
                        leading: { MbIconTile(icon: "pencil") }, trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("conversations.new.notice")
                    // Off: the row leads to the setting, for whoever may change it (054 FR-025).
                    MbListRow(
                        primary: l10n.t("conversations-kind-discussion"),
                        secondary: l10n.t(discussionsOn ? "conversations-new-discussion-hint" : "conversations-new-discussion-off"),
                        showDivider: false,
                        onTap: {
                            if discussionsOn { leaveRecipients { onNewNotice?(true) } }
                            else if model.settings?.canManage == true { leaveRecipients { showSettings = true } }
                        },
                        leading: { MbIconTile(icon: "message-circle") }, trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("conversations.new.discussion")
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            searchAndFilterHeader
            MbHairline()

            ScrollView {
                LazyVStack(spacing: 0) {
                    if let error = model.lastError, !error.isEmpty {
                        MbBanner(kind: .error, text: error)
                            .padding(.horizontal, Tokens.Space.s4)
                            .padding(.top, Tokens.Space.s3)
                    }

                    if !model.reports.isEmpty && query.isEmpty {
                        MbListRow(
                            primary: l10n.t("conversations-direct-reports"),
                            onTap: { showReports = true },
                            leading: { MbIconTile(icon: "lock") },
                            trailing: {
                                Text(verbatim: "\(model.reports.count)").mbText(theme.type.caption).monospacedDigit()
                                MbChevron()
                            }
                        )
                        .accessibilityIdentifier("conversations.reports")
                    }

                    if !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        searchResultsList
                    } else if model.isLoading && model.rows.isEmpty {
                        ProgressView()
                            .tint(colors.main)
                            .padding(.vertical, Tokens.Space.s12)
                    } else if model.rows.isEmpty {
                        MbEmptyState(
                            text: l10n.t("conversations-empty"),
                            icon: "message-circle"
                        )
                        .padding(.top, Tokens.Space.s8)
                    } else {
                        ForEach(model.rows) { row(for: $0) }
                        if model.nextBefore != nil {
                            MbButton(l10n.t("conversations-older"), variant: .secondary) {
                                Task { await model.loadOlder() }
                            }
                            .padding(Tokens.Space.s4)
                        }
                    }

                }
            }
        }
        .background(colors.bg)
        .mbLoad(owner: model, name: "list") {
            await model.loadList(silent: !model.rows.isEmpty)
            await model.loadOptions()
            await model.loadReports()
            return model.lastError == nil
        }
        .sheet(isPresented: $showRecipients) {
            RecipientSheet(model: model, onOpen: { id in
                showRecipients = false
                onOpen(id)
            }, create: AnyView(createRows))
            .mbSheetRoot()
        }
        .sheet(isPresented: $showReports, onDismiss: { model.reviewed = nil }) {
            DirectReportsSheet(model: model).mbSheetRoot()
        }
        .task {
            await model.runLiveLoop(conversationId: nil)
        }
        .sheet(isPresented: $showCreateRoom) {
            if let opts = model.options {
                CreateRoomSheet(model: model, options: opts) { _ in
                    showCreateRoom = false
                }
                .mbSheetRoot()
            }
        }
        .mbBottomSheet(isPresented: $showFilters, title: l10n.t("conversations-filter-button")) {
            MbListCard {
                let options = filterOptions
                ForEach(options, id: \.value) { option in
                    MbListRow(
                        primary: l10n.t(option.label),
                        showDivider: option.value != options.last?.value,
                        onTap: { showFilters = false; Task { await model.filter(option.value) } },
                        leading: { MbIconTile(icon: option.icon) },
                        trailing: {
                            if model.only == option.value {
                                MbIconImage(name: "check", size: 18, color: theme.colors.main)
                            } else {
                                MbChevron()
                            }
                        }
                    )
                }
            }
            .padding(Tokens.Space.s4)
        }
        .sheet(isPresented: $showSettings) {
            if let current = model.settings {
                ConversationSettingsSheet(model: model, current: current) {
                    showSettings = false
                }
                .mbSheetRoot()
            }
        }
    }

    /// FR-018: each filter is offered only to someone it applies to.
    private var filterOptions: [(value: String, label: String, icon: String)] {
        [
            ("unread", "conversations-filter-unread-only", "bell", model.items.contains { $0.unreadCount > 0 }),
            ("enquiries", "conversations-filter-enquiries", "mail", model.hasEnquiries),
            ("handover", "conversations-filter-handover", "users", model.hasHandover),
        ]
        .filter { $0.3 || model.only == $0.0 }
        .map { (value: $0.0, label: $0.1, icon: $0.2) }
    }

    @ViewBuilder
    private func row(for item: ConvRow) -> some View {
        switch item {
        case .conversation(let summary):
            ConversationSummaryRow(item: summary) { onOpen(summary.id) }
        case .thread(let thread):
            ConversationSummaryRow(thread: thread) { onOpenThread(thread.id, model.only == "handover") }
        }
    }

    private var searchAndFilterHeader: some View {
        let colors = theme.colors
        return VStack(spacing: Tokens.Space.s3) {
            HStack(spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                MbIconImage(name: "search", size: 18, color: colors.fg2)
                TextField("", text: $query)
                .mbText(theme.type.body)
                .foregroundStyle(colors.fg)
                .multilineTextAlignment(.leading)
                .mbPlaceholder(l10n.t("conversations-search-placeholder"), shown: query.isEmpty, style: theme.type.body)
                .onChange(of: query) { _, next in
                    Task { await model.search(next) }
                }
                if !query.isEmpty {
                    Button {
                        query = ""
                        model.searchHits = []
                    } label: {
                        MbIconImage(name: "x", size: 16, color: colors.fg2)
                            .frame(width: 28, height: 28)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t("conversations-cancel"))
                }
            }
            .padding(.horizontal, Tokens.Space.s3)
            .frame(minHeight: 42)
            .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .overlay(
                RoundedRectangle(cornerRadius: theme.radius.control)
                    .strokeBorder(colors.line, lineWidth: Tokens.Size.hair)
            )

                Button { showFilters = true } label: {
                    MbIconImage(name: "funnel", size: 18, color: model.only != nil ? colors.mainText : colors.fg2)
                        .frame(width: 42, height: 42)
                        .background(
                            model.only != nil ? colors.mainTint : colors.raised,
                            in: RoundedRectangle(cornerRadius: theme.radius.control)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: theme.radius.control)
                                .strokeBorder(colors.line, lineWidth: Tokens.Size.hair)
                        )
                }
                .buttonStyle(.plain)
                .accessibilityLabel(l10n.t("conversations-filter-button"))
                .accessibilityIdentifier("conversations.filter")
            }

            HStack(spacing: Tokens.Space.s2) {
                // A right-to-left scroll view may start away from its first chip, so it is put there.
                ScrollViewReader { proxy in
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: Tokens.Space.s2) {
                            filterPill("all", label: l10n.t("conversations-filter-all")).id("all")
                            filterPill("private", label: l10n.t("conversations-filter-private"))
                            filterPill("groups", label: l10n.t("conversations-filter-groups"))
                            filterPill("discussions", label: l10n.t("conversations-filter-notices"))
                        }
                    }
                    .onAppear { proxy.scrollTo("all") }
                }
                Spacer(minLength: 4)
                if model.settings?.canManage == true {
                    Button {
                        showSettings = true
                    } label: {
                        MbIconImage(name: "settings", size: 18, color: colors.fg2)
                            .frame(width: 34, height: 34)
                            .background(colors.surface, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t("conversations-settings-title"))
                }
                if model.canWrite || canCreateGroup || onNewNotice != nil {
                    Button {
                        if model.canWrite { showRecipients = true }
                        else if canCreateGroup { showCreateRoom = true }
                        else { onNewNotice?(false) }
                    } label: {
                        MbIconImage(name: "plus", size: 18, color: colors.onMain)
                            .frame(width: 34, height: 34)
                            .background(colors.main, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t(
                        model.canWrite && (canCreateGroup || onNewNotice != nil) ? "conversations-new-title"
                            : model.canWrite ? "conversations-direct-new"
                            : canCreateGroup ? "conversations-new-group" : "conversations-new-notice"
                    ))
                    .accessibilityIdentifier("conversations.new")
                }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s3)
        .background(colors.bg)
    }

    private func filterPill(_ kind: String, label: String) -> some View {
        let colors = theme.colors
        let active = model.filterKind == kind
        return Button {
            Task { await model.loadList(kind: kind) }
        } label: {
            Text(verbatim: label)
                .mbText(active ? theme.type.bodyStrong : theme.type.small)
                .foregroundStyle(active ? colors.mainText : colors.fg2)
                .padding(.horizontal, Tokens.Space.s3)
                .frame(height: 34)
                .background(active ? colors.mainTint : colors.surface, in: Capsule())
                .overlay(
                    Capsule().strokeBorder(active ? colors.main.opacity(0.28) : colors.line, lineWidth: Tokens.Size.hair)
                )
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private var searchResultsList: some View {
        let colors = theme.colors
        if model.searchRows.isEmpty && model.searchPeople.isEmpty && model.searchHits.isEmpty {
            MbEmptyState(text: l10n.t("conversations-search-empty"), icon: "search")
                .padding(.top, Tokens.Space.s8)
        } else {
            if !model.searchRows.isEmpty {
                MbSectionHeader(text: l10n.t("conversations-search-conversations"))
                ForEach(model.searchRows) { row(for: $0) }
            }
            if !model.searchPeople.isEmpty {
                MbSectionHeader(text: l10n.t("conversations-search-people"))
                ForEach(model.searchPeople, id: \.personId) { person in
                    RecipientRow(person: person) {
                        Task { if let id = await model.openDirect(person) { onOpen(id) } }
                    }
                }
            }
            if !model.searchHits.isEmpty {
                MbSectionHeader(text: l10n.t("conversations-search-messages"))
            }
            ForEach(model.searchHits, id: \.postId) { hit in
                Button { onOpen(hit.conversationId) } label: {
                    VStack(spacing: 0) {
                        HStack(alignment: .top, spacing: Tokens.Space.s3) {
                            ZStack {
                                RoundedRectangle(cornerRadius: theme.radius.control)
                                    .fill(colors.mainTint)
                                    .frame(width: 40, height: 40)
                                MbIconImage(name: "search", size: 18, color: colors.main)
                            }
                            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                                HStack {
                                    Text(verbatim: hit.conversationName)
                                        .mbText(theme.type.bodyStrong)
                                        .foregroundStyle(colors.fg)
                                        .lineLimit(1)
                                    Spacer(minLength: Tokens.Space.s2)
                                    Text(verbatim: relativeConversationTime(hit.createdAt, l10n: l10n))
                                        .mbText(theme.type.caption)
                                        .monospacedDigit()
                                        .foregroundStyle(colors.fg2)
                                }
                                Text(verbatim: "\(hit.authorLabel) · \(hit.excerpt)")
                                    .mbText(theme.type.small)
                                    .foregroundStyle(colors.fg2)
                                    .lineLimit(2)
                                    .environment(\.layoutDirection, mbContentDirection(of: hit.excerpt, fallback: direction))
                            }
                        }
                        .padding(.horizontal, Tokens.Space.s4)
                        .padding(.vertical, Tokens.Space.s3)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                        MbHairline(inset: 68)
                    }
                }
                .buttonStyle(.plain)
            }
        }
    }
}

/// One row of the list. A conversation and an older private thread (054) share it, so rows stay one height.
private struct ConversationSummaryRow: View {
    var item: ConvWire.ConversationSummary? = nil
    var thread: ConvWire.MessageItem.ThreadPayload? = nil
    let onTap: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.layoutDirection) private var direction

    private var title: String { item?.title ?? thread?.label ?? "" }
    private var muted: Bool { item?.muted == true }
    private var unread: Int { Int(item?.unreadCount ?? 0) }
    private var time: Date? { item?.updatedAt ?? thread?.updatedAt }

    /// FR-017: the role or kind, then the last message.
    private var preview: String {
        let label: String
        let excerpt: String
        if let item {
            label = item.isDirect
                ? roleTitle(item.peer?.role ?? "", formOfAddress: nil, l10n)
                : l10n.t(item.kind == .noticeDiscussion ? "conversations-kind-discussion" : "conversations-kind-room")
            excerpt = (item.latestExcerpt?.isEmpty == false) ? (item.latestExcerpt ?? "") : item.purpose
        } else {
            label = l10n.t("conversations-kind-thread")
            excerpt = thread?.title ?? ""
        }
        return excerpt.isEmpty ? label : "\(label) · \(excerpt)"
    }

    var body: some View {
        let colors = theme.colors
        let isNotice = item?.kind == .noticeDiscussion
        Button(action: onTap) {
            VStack(spacing: 0) {
                HStack(alignment: .center, spacing: Tokens.Space.s3) {
                    ZStack {
                        RoundedRectangle(cornerRadius: theme.radius.card)
                            .fill(isNotice ? colors.secondUi.opacity(0.14) : colors.mainTint)
                            .frame(width: 46, height: 46)
                        if item?.isDirect == true {
                            Text(verbatim: conversationInitials(from: title))
                                .mbText(theme.type.bodyStrong)
                                .foregroundStyle(colors.mainText)
                        } else {
                            MbIconImage(
                                name: thread != nil ? "mail" : isNotice ? "inbox" : "users",
                                size: 20,
                                color: isNotice ? colors.secondUi : colors.main
                            )
                        }
                    }

                    VStack(alignment: .leading, spacing: 4) {
                        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s2) {
                            Text(verbatim: title)
                                .mbText(theme.type.bodyStrong)
                                .foregroundStyle(colors.fg)
                                .lineLimit(1)
                            if muted {
                                MbIconImage(name: "bell", size: 13, color: colors.stone)
                            }
                            Spacer(minLength: Tokens.Space.s2)
                            Text(verbatim: time.map { relativeConversationTime($0, l10n: l10n) } ?? "")
                                .mbText(theme.type.caption)
                                .monospacedDigit()
                                .foregroundStyle(unread > 0 ? colors.mainText : colors.fg2)
                        }

                        HStack(alignment: .center, spacing: Tokens.Space.s2) {
                            Text(verbatim: preview)
                                .mbText(theme.type.small)
                                .foregroundStyle(unread > 0 ? colors.fg : colors.fg2)
                                .lineLimit(1)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .environment(\.layoutDirection, mbContentDirection(of: preview, fallback: direction))

                            if unread > 0 {
                                Text(verbatim: "\(unread)")
                                    .mbText(theme.type.caption)
                                    .fontWeight(.semibold)
                                    .monospacedDigit()
                                    .foregroundStyle(colors.onMain)
                                    .padding(.horizontal, 7)
                                    .frame(minWidth: 22, minHeight: 22)
                                    .background(colors.main, in: Capsule())
                            }
                        }
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s3)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())

                MbHairline(inset: 74)
            }
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Detail screen

private enum PostActionPrompt: Identifiable {
    case report(ConvWire.ConversationPost)
    case hide(ConvWire.ConversationPost)
    case correct(ConvWire.ConversationPost)
    case roomState(action: String, title: String)

    var id: String {
        switch self {
        case .report(let p): "report-\(p.id)"
        case .hide(let p): "hide-\(p.id)"
        case .correct(let p): "correct-\(p.id)"
        case .roomState(let a, _): "room-\(a)"
        }
    }
}

private struct ConversationDetailView: View {
    @State private var model: ConversationsModel
    @State private var draft = ""
    @State private var replyTarget: ConvWire.ConversationPost?
    @State private var highlightedPostId: String?
    @State private var showCreatePoll = false
    @State private var activePrompt: PostActionPrompt?
    @State private var showGuardianNotice = true
    @State private var toastText: String?
    @State private var hasScrolledInitially = false
    @FocusState private var composerFocused: Bool
    let conversationId: String
    /// 054 FR-014: «الملف» opens the other person's page (`true` for staff).
    let onProfile: (Bool, String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.layoutDirection) private var direction

    init(
        service: any ConversationsService, schoolId: String, role: String, conversationId: String,
        onProfile: @escaping (Bool, String) -> Void
    ) {
        self.onProfile = onProfile
        _model = State(initialValue: ConversationsModel(service: service, schoolId: schoolId, role: role))
        self.conversationId = conversationId
    }

    var body: some View {
        let colors = theme.colors
        Group {
            if model.accessDenied {
                MbEmptyState(text: l10n.t("conversations-error-denied"), icon: "lock")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(colors.bg)
            } else {
                ScrollViewReader { proxy in
                    VStack(spacing: 0) {
                        if let summary = model.activeSummary {
                            roomBanners(summary, scrollProxy: proxy)
                        }

                        if let toastText {
                            MbBanner(kind: .info, text: toastText)
                                .padding(.horizontal, Tokens.Space.s4)
                                .padding(.top, Tokens.Space.s2)
                        }

                        if let err = model.lastError, !err.isEmpty {
                            MbBanner(kind: .error, text: err)
                                .padding(.horizontal, Tokens.Space.s4)
                                .padding(.top, Tokens.Space.s2)
                        }

                        ScrollView {
                            LazyVStack(spacing: Tokens.Space.s3) {
                                if model.isLoading && model.posts.isEmpty {
                                    ProgressView()
                                        .tint(colors.main)
                                        .padding(.vertical, Tokens.Space.s12)
                                } else if model.posts.isEmpty && model.pendingSends.isEmpty {
                                    MbEmptyState(
                                        text: model.activeSummary?.kind == .noticeDiscussion
                                            ? l10n.t("conversations-empty-discussion")
                                            : l10n.t("conversations-empty-chat"),
                                        icon: "message-circle"
                                    )
                                    .padding(.top, Tokens.Space.s8)
                                }

                                ForEach(model.posts, id: \.id) { post in
                                    ConversationPostBubble(
                                        post: post,
                                        summary: model.activeSummary,
                                        isHighlighted: highlightedPostId == post.id,
                                        onTapQuote: { targetId in
                                            jumpToPost(targetId, proxy: proxy)
                                        },
                                        onVote: { kind, active, optionId in
                                            Task {
                                                await model.vote(
                                                    conversationId: conversationId,
                                                    postId: post.id,
                                                    voteKind: kind,
                                                    active: active,
                                                    pollOptionId: optionId
                                                )
                                            }
                                        },
                                        onReply: {
                                            replyTarget = post
                                            composerFocused = true
                                        },
                                        onReport: { activePrompt = .report(post) },
                                        onCorrect: { activePrompt = .correct(post) },
                                        onPinToggle: {
                                            let isPinned = model.activeSummary?.pinnedPostId == post.id
                                            Task {
                                                _ = await model.moderate(
                                                    conversationId: conversationId,
                                                    action: isPinned ? "unpin_post" : "pin_post",
                                                    reason: isPinned ? l10n.t("conversations-unpin") : l10n.t("conversations-pin"),
                                                    targetPostId: post.id
                                                )
                                            }
                                        },
                                        onHide: { activePrompt = .hide(post) }
                                    )
                                    .id(post.id)
                                }

                                ForEach(model.pendingSends) { pending in
                                    pendingBubble(pending)
                                        .id("pending-\(pending.id)")
                                }

                                Color.clear
                                    .frame(height: 1)
                                    .id("conv-bottom-anchor")
                            }
                            .padding(.horizontal, Tokens.Space.s3)
                            .padding(.vertical, Tokens.Space.s3)
                        }
                        .scrollDismissesKeyboard(.interactively)
                        .refreshable {
                            await model.sync(conversationId: conversationId, fullReload: true)
                        }
                        .onChange(of: model.posts.last?.id) { oldId, newId in
                            guard let newId, newId != oldId else { return }
                            if !hasScrolledInitially {
                                hasScrolledInitially = true
                                DispatchQueue.main.async {
                                    proxy.scrollTo("conv-bottom-anchor", anchor: .bottom)
                                }
                            } else {
                                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.22)) {
                                    proxy.scrollTo("conv-bottom-anchor", anchor: .bottom)
                                }
                            }
                        }
                        .onChange(of: model.pendingSends.count) { _, count in
                            if count > 0 {
                                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) {
                                    proxy.scrollTo("conv-bottom-anchor", anchor: .bottom)
                                }
                            }
                        }
                    }
                    .background(colors.bg)
                    .safeAreaInset(edge: .bottom, spacing: 0) {
                        if let summary = model.activeSummary, summary.canPost {
                            composerBar(summary: summary, proxy: proxy)
                        }
                    }
                    .toolbar {
                        if let summary = model.activeSummary {
                            ToolbarItem(placement: .principal) {
                                roomToolbarTitle(summary)
                            }
                            ToolbarItemGroup(placement: .topBarTrailing) {
                                if let profile = summary.peer?.profile {
                                    Button { onProfile(profile.kind == .staff, profile.id) } label: {
                                        MbIconImage(name: "user", size: 18, color: theme.colors.fg)
                                    }
                                    .accessibilityLabel(l10n.t("conversations-profile"))
                                    .accessibilityIdentifier("conversation.profile")
                                }
                                roomToolbarActions(summary)
                            }
                        }
                    }
                }
            }
        }
        // The room loads once; coming back to it fetches only what changed meanwhile (028 FR-036).
        .mbLoad(id: conversationId, owner: model, name: "room", refreshable: false) {
            hasScrolledInitially = false
            draft = model.draft(for: conversationId, visibility: "public")
            await model.sync(conversationId: conversationId, fullReload: true)
            return model.lastError == nil
        }
        .task(id: conversationId) {
            if model.activeSummary?.id == conversationId {
                await model.sync(conversationId: conversationId, silent: true)
            }
            await model.runLiveLoop(conversationId: conversationId)
        }
        .sheet(isPresented: $showCreatePoll) {
            CreatePollSheet { question, options in
                showCreatePoll = false
                Task {
                    await model.sendPost(
                        conversationId: conversationId,
                        visibility: "public",
                        text: question,
                        pollOptions: options
                    )
                }
            }
            .mbSheetRoot()
        }
        .sheet(item: $activePrompt) { prompt in
            ConversationActionSheet(prompt: prompt) { reason, correctionText in
                activePrompt = nil
                Task {
                    switch prompt {
                    case .report(let post):
                        if await model.report(conversationId: conversationId, postId: post.id, reason: reason) {
                            showToast(l10n.t("conversations-report-sent"))
                        }
                    case .hide(let post):
                        _ = await model.moderate(
                            conversationId: conversationId,
                            action: "hide_post",
                            reason: reason,
                            targetPostId: post.id
                        )
                    case .correct(let post):
                        _ = await model.moderate(
                            conversationId: conversationId,
                            action: "correction",
                            reason: reason,
                            targetPostId: post.id,
                            correctionText: correctionText
                        )
                    case .roomState(let action, _):
                        _ = await model.moderate(
                            conversationId: conversationId,
                            action: action,
                            reason: reason
                        )
                    }
                }
            }
            .mbSheetRoot()
        }
    }

    private func roomToolbarTitle(_ summary: ConvWire.ConversationSummary) -> some View {
        let colors = theme.colors
        let membersLabel = summary.isDirect
            ? summary.peer.map { roleTitle($0.role, formOfAddress: nil, l10n) } ?? ""
            : "\(summary.memberCount) \(l10n.t("conversations-members-count"))"
        return VStack(alignment: .center, spacing: 1) {
            Text(verbatim: summary.title)
                .mbText(theme.type.bodyStrong)
                .foregroundStyle(colors.fg)
                .lineLimit(1)
            HStack(spacing: 5) {
                Circle()
                    .fill(model.isLiveConnected ? colors.present : colors.stone)
                    .frame(width: 6, height: 6)
                Text(verbatim: membersLabel)
                    .mbText(theme.type.caption)
                    .monospacedDigit()
                    .foregroundStyle(colors.fg2)
                if summary.muted {
                    let mutedLabel = "· \(l10n.t("conversations-muted"))"
                    Text(verbatim: mutedLabel)
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                }
            }
        }
    }

    @ViewBuilder
    private func roomToolbarActions(_ summary: ConvWire.ConversationSummary) -> some View {
        let colors = theme.colors
        if summary.kind == .groupRoom && !summary.isDirect {
            Button {
                Task { await model.toggleMute(conversationId: conversationId) }
            } label: {
                MbIconImage(
                    name: "bell",
                    size: 18,
                    color: summary.muted ? colors.stone : colors.fg
                )
                .opacity(summary.muted ? 0.55 : 1)
            }
            .accessibilityLabel(summary.muted ? l10n.t("conversations-unmute") : l10n.t("conversations-mute"))
        }

        Menu {
            Button {
                Task { await model.sync(conversationId: conversationId, fullReload: true) }
            } label: {
                Label(l10n.t("conversations-refresh"), systemImage: "arrow.clockwise")
            }

            if summary.kind == .groupRoom || summary.isDirect {
                Button {
                    Task { await model.toggleMute(conversationId: conversationId) }
                } label: {
                    Label(
                        summary.muted ? l10n.t("conversations-unmute") : l10n.t("conversations-mute"),
                        systemImage: summary.muted ? "bell" : "bell.slash"
                    )
                }
            }

            if summary.canModerate {
                Divider()
                if summary.state == .active {
                    Button {
                        activePrompt = .roomState(action: "close", title: l10n.t("conversations-close"))
                    } label: {
                        Label(l10n.t("conversations-close"), systemImage: "lock")
                    }
                } else if summary.state == .closed {
                    Button {
                        activePrompt = .roomState(action: "reopen", title: l10n.t("conversations-reopen"))
                    } label: {
                        Label(l10n.t("conversations-reopen"), systemImage: "lock.open")
                    }
                }
                if summary.state != .archived {
                    Button(role: .destructive) {
                        activePrompt = .roomState(action: "archive", title: l10n.t("conversations-archive"))
                    } label: {
                        Label(l10n.t("conversations-archive"), systemImage: "archivebox")
                    }
                }
            }
        } label: {
            MbIconImage(name: "ellipsis", size: 18, color: colors.fg)
        }
        .tint(nil)
        .accessibilityLabel(l10n.t("conversations-title"))
    }

    @ViewBuilder
    private func roomBanners(_ summary: ConvWire.ConversationSummary, scrollProxy: ScrollViewProxy) -> some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            if let pinned = summary.pinnedText, !pinned.isEmpty {
                Button {
                    if let pid = summary.pinnedPostId {
                        jumpToPost(pid, proxy: scrollProxy)
                    }
                } label: {
                    HStack(spacing: Tokens.Space.s2) {
                        Rectangle()
                            .fill(colors.main)
                            .frame(width: 3)
                            .clipShape(Capsule())
                        VStack(alignment: .leading, spacing: 1) {
                            Text(verbatim: l10n.t("conversations-pinned"))
                                .mbText(theme.type.caption)
                                .fontWeight(.semibold)
                                .foregroundStyle(colors.mainText)
                            Text(verbatim: pinned)
                                .mbText(theme.type.caption)
                                .foregroundStyle(colors.fg)
                                .lineLimit(1)
                        }
                        Spacer()
                    }
                    // The accent bar has no height of its own: without this it grew to fill the screen.
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s2)
                    .background(colors.surface)
                }
                .buttonStyle(.plain)
                MbHairline()
            }

            if showGuardianNotice && (summary.includesGuardians || summary.kind == .noticeDiscussion) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "info", size: 14, color: colors.fg2)
                    Text(verbatim: summary.kind == .noticeDiscussion
                         ? l10n.t("conversations-public-warning")
                         : l10n.t("conversations-guardian-warning"))
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Button {
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.15)) { showGuardianNotice = false }
                    } label: {
                        MbIconImage(name: "x", size: 14, color: colors.fg2)
                            .frame(width: 24, height: 24)
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .background(colors.surface.opacity(0.65))
                MbHairline()
            }

            // 054: who can read this, and each time the administration did.
            if summary.isDirect {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    // The title bar belongs to the shell, so the banner says who this is.
                    Text(verbatim: summary.title)
                        .mbText(theme.type.bodyStrong)
                        .foregroundStyle(colors.fg)
                    Text(verbatim: l10n.t("conversations-direct-private"))
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                    ForEach(Array((summary.reviews ?? []).enumerated()), id: \.offset) { _, review in
                        Text(verbatim: l10n.t("conversations-review-notice", review.actor, directDateTime(review.at), review.reason))
                            .mbText(theme.type.caption)
                            .foregroundStyle(colors.fg)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .background(colors.surface)
                MbHairline()
            }

            if !summary.canPost {
                let stateText: String = switch summary.state {
                case .closed: l10n.t("conversations-closed-banner")
                case .paused: l10n.t("conversations-paused-banner")
                case .archived: l10n.t("conversations-archived-banner")
                case .active: l10n.t("conversations-disabled-banner")
                }
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "lock", size: 15, color: colors.fg2)
                    Text(verbatim: summary.isDirect ? l10n.t("conversations-direct-readonly") : stateText)
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .background(colors.surface)
                MbHairline()
            }
        }
    }

    private func composerBar(summary: ConvWire.ConversationSummary, proxy: ScrollViewProxy) -> some View {
        let colors = theme.colors
        let canSend = !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        return VStack(spacing: 0) {
            MbHairline()

            if let target = replyTarget {
                HStack(spacing: Tokens.Space.s2) {
                    Rectangle()
                        .fill(colors.main)
                        .frame(width: 3, height: 32)
                        .clipShape(Capsule())
                    VStack(alignment: .leading, spacing: 1) {
                        let replyHeading = "\(l10n.t("conversations-replying-to")) \(target.authorLabel)"
                        Text(verbatim: replyHeading)
                            .mbText(theme.type.caption)
                            .fontWeight(.semibold)
                            .foregroundStyle(colors.mainText)
                            .lineLimit(1)
                        Text(verbatim: clampedQuoteText(target.body))
                            .mbText(theme.type.caption)
                            .foregroundStyle(colors.fg2)
                            .lineLimit(1)
                    }
                    Spacer()
                    Button {
                        replyTarget = nil
                    } label: {
                        MbIconImage(name: "x", size: 16, color: colors.fg2)
                            .frame(width: 30, height: 30)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t("conversations-cancel"))
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s2)
                .background(colors.surface)
                MbHairline()
            }

            HStack(alignment: .bottom, spacing: Tokens.Space.s2) {
                if summary.kind == .groupRoom {
                    Button {
                        showCreatePoll = true
                    } label: {
                        MbIconImage(name: "chart-bar", size: 20, color: colors.main)
                            .frame(width: 40, height: 40)
                            .background(colors.mainTint, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(l10n.t("conversations-poll-create"))
                }

                TextField(
                    "",
                    text: $draft,
                    prompt: Text(verbatim: summary.isDirect
                                 ? l10n.t("conversations-placeholder-private")
                                 : summary.kind != .noticeDiscussion
                                 ? l10n.t("conversations-placeholder-chat")
                                 : l10n.t("conversations-placeholder-question"))
                        .foregroundStyle(colors.fg2),
                    axis: .vertical
                )
                .mbText(theme.type.body)
                .foregroundStyle(colors.fg)
                .lineLimit(1...5)
                .focused($composerFocused)
                .padding(.horizontal, Tokens.Space.s3)
                .padding(.vertical, 9)
                .frame(minHeight: 40)
                .background(colors.raised, in: RoundedRectangle(cornerRadius: 20))
                .overlay(
                    RoundedRectangle(cornerRadius: 20)
                        .strokeBorder(composerFocused ? colors.main.opacity(0.5) : colors.line, lineWidth: Tokens.Size.hair)
                )
                .onChange(of: draft) { _, next in
                    model.setDraft(next, for: conversationId, visibility: "public", targetId: replyTarget?.id ?? "root")
                }

                Button {
                    let textToSend = draft
                    let parent = summary.kind == .noticeDiscussion ? replyTarget?.id : nil
                    let quote = summary.kind != .noticeDiscussion ? replyTarget?.id : nil
                    draft = ""
                    replyTarget = nil
                    Task {
                        await model.sendPost(
                            conversationId: conversationId,
                            visibility: "public",
                            text: textToSend,
                            parentPostId: parent,
                            quotedPostId: quote
                        )
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) {
                            proxy.scrollTo("conv-bottom-anchor", anchor: .bottom)
                        }
                    }
                } label: {
                    MbIconImage(name: "send", size: 19, color: canSend ? colors.onMain : colors.stone)
                        .frame(width: 40, height: 40)
                        .background(canSend ? colors.main : colors.surface, in: Circle())
                }
                .buttonStyle(.plain)
                .disabled(!canSend)
                .accessibilityLabel(
                    summary.kind != .noticeDiscussion
                        ? l10n.t("conversations-send-chat")
                        : l10n.t("conversations-send-public")
                )
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .background(colors.bg)
        }
    }

    private func pendingBubble(_ pending: PendingConversationSend) -> some View {
        let colors = theme.colors
        return HStack(spacing: Tokens.Space.s3) {
            Text(verbatim: pending.text)
                .mbText(theme.type.body)
                .foregroundStyle(colors.fg2)
                .frame(maxWidth: .infinity, alignment: .leading)
            if pending.failed {
                MbButton(l10n.t("conversations-retry"), variant: .secondary) {
                    Task { await model.retryPending(clientId: pending.clientId) }
                }
            } else {
                HStack(spacing: 6) {
                    ProgressView().scaleEffect(0.75)
                    Text(verbatim: l10n.t("conversations-pending"))
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                }
            }
        }
        .padding(Tokens.Space.s3)
        .background(colors.surface, in: RoundedRectangle(cornerRadius: theme.radius.card))
        .overlay(
            RoundedRectangle(cornerRadius: theme.radius.card)
                .strokeBorder(colors.line, lineWidth: Tokens.Size.hair)
        )
    }

    private func jumpToPost(_ postId: String, proxy: ScrollViewProxy) {
        withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.28)) {
            proxy.scrollTo(postId, anchor: .center)
            highlightedPostId = postId
        }
        Task {
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            if highlightedPostId == postId {
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.35)) {
                    highlightedPostId = nil
                }
            }
        }
    }

    private func showToast(_ text: String) {
        withAnimation(reduceMotion ? nil : .default) { toastText = text }
        Task {
            try? await Task.sleep(nanoseconds: 2_500_000_000)
            withAnimation(reduceMotion ? nil : .default) { toastText = nil }
        }
    }
}

// MARK: - Message bubble

private func clampedQuoteText(_ raw: String) -> String {
    let collapsed = raw
        .replacingOccurrences(of: "\n", with: " ")
        .trimmingCharacters(in: .whitespacesAndNewlines)
    if collapsed.count <= 160 { return collapsed }
    return String(collapsed.prefix(159)) + "…"
}

private struct ConversationPostBubble: View {
    let post: ConvWire.ConversationPost
    let summary: ConvWire.ConversationSummary?
    let isHighlighted: Bool
    let onTapQuote: (String) -> Void
    let onVote: (_ kind: String, _ active: Bool, _ optionId: String?) -> Void
    let onReply: () -> Void
    let onReport: () -> Void
    let onCorrect: () -> Void
    let onPinToggle: () -> Void
    let onHide: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.layoutDirection) private var direction

    private var bubbleFill: Color {
        let colors = theme.colors
        if isHighlighted { return colors.mainTint }
        if post.isOfficialAnswer { return colors.present.opacity(0.09) }
        if post.isOwn { return colors.mainTint.opacity(0.55) }
        return colors.raised
    }

    private var bubbleBorder: Color {
        let colors = theme.colors
        if isHighlighted { return colors.main }
        if post.isOfficialAnswer { return colors.present.opacity(0.35) }
        if post.isOwn { return colors.main.opacity(0.22) }
        return colors.line
    }

    var body: some View {
        let colors = theme.colors
        let isPinned = summary?.pinnedPostId == post.id
        let isCompact = post.body.count < 28 && post.quotedPost == nil && (post.pollOptions?.isEmpty ?? true)
        let bubbleShape = UnevenRoundedRectangle(
            topLeadingRadius: post.isOwn ? 6 : theme.radius.card,
            bottomLeadingRadius: theme.radius.card,
            bottomTrailingRadius: theme.radius.card,
            topTrailingRadius: post.isOwn ? theme.radius.card : 6
        )

        HStack(alignment: .bottom, spacing: 0) {
            if !post.isOwn {
                Spacer(minLength: 52)
            }

            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                HStack(alignment: .center, spacing: Tokens.Space.s2) {
                    ZStack {
                        Circle()
                            .fill(post.isOwn ? colors.main.opacity(0.16) : colors.surface)
                            .frame(width: 26, height: 26)
                        Text(verbatim: conversationInitials(from: post.authorLabel))
                            .font(.system(size: 10.5, weight: .semibold))
                            .foregroundStyle(post.isOwn ? colors.mainText : colors.fg)
                    }

                    Text(verbatim: post.authorLabel)
                        .mbText(theme.type.small)
                        .fontWeight(.semibold)
                        .foregroundStyle(colors.fg)
                        .lineLimit(1)

                    if post.isOfficialAnswer {
                        HStack(spacing: 3) {
                            MbIconImage(name: "circle-check", size: 12, color: colors.present)
                            Text(verbatim: l10n.t("conversations-official-answer"))
                                .mbText(theme.type.caption)
                                .fontWeight(.semibold)
                                .foregroundStyle(colors.present)
                        }
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .background(colors.present.opacity(0.12), in: Capsule())
                    }

                    if isPinned {
                        Text(verbatim: l10n.t("conversations-pinned"))
                            .mbText(theme.type.caption)
                            .foregroundStyle(colors.mainText)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(colors.mainTint, in: Capsule())
                    }

                    Spacer(minLength: Tokens.Space.s2)

                    Text(verbatim: relativeConversationTime(post.createdAt, l10n: l10n))
                        .mbText(theme.type.caption)
                        .monospacedDigit()
                        .foregroundStyle(colors.fg2)
                }

                if post.correctsPostId != nil {
                    Text(verbatim: l10n.t("conversations-correction-label"))
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.mainText)
                }

                if let q = post.quotedPost {
                    Button {
                        onTapQuote(q.postId)
                    } label: {
                        HStack(spacing: Tokens.Space.s2) {
                            Rectangle()
                                .fill(colors.main)
                                .frame(width: 3)
                                .clipShape(Capsule())
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: q.authorLabel)
                                    .mbText(theme.type.caption)
                                    .fontWeight(.semibold)
                                    .foregroundStyle(colors.mainText)
                                    .lineLimit(1)
                                Text(verbatim: clampedQuoteText(q.body))
                                    .mbText(theme.type.caption)
                                    .foregroundStyle(colors.fg2)
                                    .lineLimit(2)
                                    .multilineTextAlignment(.leading)
                                    .environment(\.layoutDirection, mbContentDirection(of: q.body, fallback: direction))
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .padding(.horizontal, Tokens.Space.s2)
                        .padding(.vertical, 6)
                        .background(colors.surface.opacity(0.85), in: RoundedRectangle(cornerRadius: theme.radius.control))
                    }
                    .buttonStyle(.plain)
                }

                Text(verbatim: post.body)
                    .mbText(theme.type.body)
                    .foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .textSelection(.enabled)
                    .environment(\.layoutDirection, mbContentDirection(of: post.body, fallback: direction))

                if let opts = post.pollOptions, !opts.isEmpty {
                    PollOptionsBlock(options: opts, canVote: summary?.canPost == true) { optionId in
                        onVote("poll", true, optionId)
                    }
                }

                // Action bar: Reply 1st from leading edge (right in RTL), Like 2nd (grows into free middle), ⋯ pinned on trailing edge
                HStack(spacing: Tokens.Space.s2) {
                    if summary?.canPost == true {
                        Button(action: onReply) {
                            MbIconImage(name: "reply", size: 16, color: colors.fg2)
                                .frame(width: 32, height: 32)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(l10n.t("conversations-reply"))
                    }

                    if summary?.kind == .noticeDiscussion && post.kind == .question {
                        reactionButton(
                            active: post.usefulVoted,
                            count: post.usefulCount,
                            label: l10n.t("conversations-useful")
                        ) {
                            onVote("useful", !post.usefulVoted, nil)
                        }
                    } else if summary?.kind == .groupRoom {
                        reactionButton(
                            active: post.liked,
                            count: post.likeCount,
                            label: l10n.t("conversations-like")
                        ) {
                            onVote("like", !post.liked, nil)
                        }
                    }

                    Spacer(minLength: Tokens.Space.s2)

                    Menu {
                        if (post.isOwn || summary?.canModerate == true) && summary?.isDirect != true {
                            Button(action: onCorrect) {
                                Label(l10n.t("conversations-correct"), systemImage: "pencil")
                            }
                        }
                        if summary?.canModerate == true {
                            Button(action: onPinToggle) {
                                Label(
                                    isPinned ? l10n.t("conversations-unpin") : l10n.t("conversations-pin"),
                                    systemImage: isPinned ? "pin.slash" : "pin"
                                )
                            }
                            Button(role: .destructive, action: onHide) {
                                Label(l10n.t("conversations-hide"), systemImage: "eye.slash")
                            }
                        }
                        Button(role: .destructive, action: onReport) {
                            Label(l10n.t("conversations-report"), systemImage: "flag")
                        }
                    } label: {
                        MbIconImage(name: "ellipsis", size: 16, color: colors.fg2)
                            .frame(width: 32, height: 32)
                            .contentShape(Rectangle())
                    }
                    .tint(nil)
                    .accessibilityLabel(l10n.t("conversations-title"))
                }
                .frame(height: 32)
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2 + 2)
            .frame(minWidth: 210, maxWidth: isCompact ? 275 : .infinity, alignment: .leading)
            .background(bubbleFill, in: bubbleShape)
            .overlay(
                bubbleShape
                    .strokeBorder(bubbleBorder, lineWidth: isHighlighted ? 1.5 : Tokens.Size.hair)
            )
            .animation(reduceMotion ? nil : .easeInOut(duration: 0.2), value: isHighlighted)

            if post.isOwn {
                Spacer(minLength: 52)
            }
        }
    }

    private func reactionButton(active: Bool, count: Int, label: String, action: @escaping () -> Void) -> some View {
        let colors = theme.colors
        return Button(action: action) {
            HStack(spacing: 5) {
                MbIconImage(name: "thumbs-up", size: 15, color: active ? colors.main : colors.fg2)
                if count > 0 {
                    Text(verbatim: "\(count)")
                        .mbText(theme.type.caption)
                        .fontWeight(active ? .semibold : .regular)
                        .monospacedDigit()
                        .foregroundStyle(active ? colors.mainText : colors.fg2)
                }
            }
            .padding(.horizontal, count > 0 ? 9 : 7)
            .frame(height: 32)
            .background(active ? colors.mainTint : Color.clear, in: Capsule())
            .overlay(
                Capsule().strokeBorder(active ? colors.main.opacity(0.32) : Color.clear, lineWidth: Tokens.Size.hair)
            )
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(count > 0 ? "\(label) \(count)" : label)
    }
}

// MARK: - Poll block

private struct PollOptionsBlock: View {
    let options: [ConvWire.PollOptionSummary]
    let canVote: Bool
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var totalVotes: Int {
        options.reduce(0) { $0 + $1.votes }
    }

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: 6) {
            ForEach(options, id: \.id) { opt in
                let fraction = totalVotes > 0 ? Double(opt.votes) / Double(totalVotes) : 0
                let percent = Int((fraction * 100).rounded())
                Button {
                    if canVote { onSelect(opt.id) }
                } label: {
                    ZStack(alignment: .leading) {
                        GeometryReader { geo in
                            RoundedRectangle(cornerRadius: theme.radius.control)
                                .fill(opt.selected ? colors.main.opacity(0.18) : colors.surface)
                                .frame(width: max(0, geo.size.width * fraction))
                                .animation(reduceMotion ? nil : .easeOut(duration: 0.25), value: fraction)
                        }
                        HStack(spacing: Tokens.Space.s2) {
                            if opt.selected {
                                MbIconImage(name: "circle-check", size: 16, color: colors.main)
                            } else {
                                Circle()
                                    .strokeBorder(colors.stone, lineWidth: 1.5)
                                    .frame(width: 15, height: 15)
                            }
                            Text(verbatim: opt.label)
                                .mbText(opt.selected ? theme.type.bodyStrong : theme.type.small)
                                .foregroundStyle(colors.fg)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            if totalVotes > 0 {
                                Text(verbatim: "\(percent)%")
                                    .mbText(theme.type.caption)
                                    .fontWeight(.semibold)
                                    .monospacedDigit()
                                    .foregroundStyle(opt.selected ? colors.mainText : colors.fg2)
                            }
                        }
                        .padding(.horizontal, Tokens.Space.s3)
                        .padding(.vertical, 9)
                    }
                    .frame(minHeight: 40)
                    .background(colors.bg.opacity(0.6), in: RoundedRectangle(cornerRadius: theme.radius.control))
                    .overlay(
                        RoundedRectangle(cornerRadius: theme.radius.control)
                            .strokeBorder(opt.selected ? colors.main : colors.line, lineWidth: opt.selected ? 1.2 : Tokens.Size.hair)
                    )
                    .clipShape(RoundedRectangle(cornerRadius: theme.radius.control))
                }
                .buttonStyle(.plain)
                .disabled(!canVote)
            }

            HStack(spacing: Tokens.Space.s2) {
                let votesLabel = "\(totalVotes) \(l10n.t("conversations-poll-votes"))"
                Text(verbatim: votesLabel)
                    .mbText(theme.type.caption)
                    .monospacedDigit()
                    .foregroundStyle(colors.fg2)
                if canVote {
                    let hintLabel = "· \(l10n.t("conversations-poll-vote-hint"))"
                    Text(verbatim: hintLabel)
                        .mbText(theme.type.caption)
                        .foregroundStyle(colors.fg2)
                        .lineLimit(1)
                }
            }
            .padding(.top, 2)
        }
        .padding(.top, 2)
    }
}

// MARK: - Sheets

private struct CreatePollSheet: View {
    let onCreate: (_ question: String, _ options: [String]) -> Void

    @State private var question = ""
    @State private var options = ["", ""]
    @Environment(\.dismiss) private var dismiss
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    private var cleanedOptions: [String] {
        options.map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
    }

    private var canSubmit: Bool {
        !question.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && cleanedOptions.count >= 2
    }

    var body: some View {
        let colors = theme.colors
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: l10n.t("conversations-poll-question"))
                            .mbText(theme.type.small)
                            .foregroundStyle(colors.fg2)
                        TextField("", text: $question, axis: .vertical)
                            .mbText(theme.type.body)
                            .lineLimit(1...3)
                            .padding(Tokens.Space.s3)
                            .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                            .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                    }

                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        ForEach(options.indices, id: \.self) { idx in
                            let optionPrompt = "\(l10n.t("conversations-poll-option")) \(idx + 1)"
                            HStack(spacing: Tokens.Space.s2) {
                                TextField("", text: $options[idx])
                                .mbText(theme.type.body)
                                .mbPlaceholder(optionPrompt, shown: options[idx].isEmpty, style: theme.type.body)
                                .padding(Tokens.Space.s3)
                                .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                                .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))

                                if options.count > 2 {
                                    Button {
                                        options.remove(at: idx)
                                    } label: {
                                        MbIconImage(name: "x", size: 16, color: colors.fg2)
                                            .frame(width: 34, height: 34)
                                            .background(colors.surface, in: Circle())
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }

                        if options.count < 6 {
                            MbButton(l10n.t("conversations-poll-option"), variant: .secondary, icon: "plus") {
                                options.append("")
                            }
                        }
                    }

                    MbButton(l10n.t("conversations-poll-create"), variant: .primary, size: .wide, enabled: canSubmit) {
                        onCreate(question.trimmingCharacters(in: .whitespacesAndNewlines), cleanedOptions)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .background(colors.bg)
            .navigationTitle(l10n.t("conversations-poll-create"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l10n.t("conversations-cancel")) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

private struct CreateRoomSheet: View {
    let model: ConversationsModel
    let options: ConvWire.ConversationOptions
    let onCreated: (String) -> Void

    @State private var name = ""
    @State private var purpose = ""
    @State private var audience = RoomAudience()
    @State private var preview: ConvWire.RoomPreviewResponse?
    @State private var previewing = false
    @State private var creating = false

    @Environment(\.dismiss) private var dismiss
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    private var selectedSegments: [ConvWire.SegmentInput] {
        audience.segments.compactMap { seg in
            ConvWire.SegmentInput.KindPayload(rawValue: seg.kind).map {
                ConvWire.SegmentInput(kind: $0, groupId: seg.groupId, membershipId: seg.membershipId)
            }
        }
    }

    private var canCreate: Bool {
        !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && preview != nil
            && !previewing
            && !creating
    }

    var body: some View {
        let colors = theme.colors
        // Same shape as every other sheet (#36): leading title, plain cancel, raised panel, sticky footer.
        VStack(spacing: 0) {
            HStack {
                Text(verbatim: l10n.t("conversations-new-group")).mbText(theme.type.heading).foregroundStyle(colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Button(l10n.t("conversations-cancel")) { dismiss() }.mbText(theme.type.bodyStrong).foregroundStyle(colors.mainText)
            }
            .padding(Tokens.Space.s4)
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    if let err = model.lastError, !err.isEmpty {
                        MbBanner(kind: .error, text: err)
                    }

                    // Basic details
                    VStack(spacing: Tokens.Space.s3) {
                        fieldBlock(title: l10n.t("conversations-room-name"), text: $name)
                        fieldBlock(title: l10n.t("conversations-room-purpose"), text: $purpose)
                    }

                    RoomAudiencePicker(audience: $audience, options: options)
                }
                .padding(Tokens.Space.s4)
            }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                VStack(spacing: Tokens.Space.s2) {
                    MbHairline()
                    VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                        if previewing {
                            HStack(spacing: Tokens.Space.s2) {
                                ProgressView().scaleEffect(0.8).tint(colors.main)
                                Text(verbatim: l10n.t("conversations-preview-reach"))
                                    .mbText(theme.type.caption)
                                    .foregroundStyle(colors.fg2)
                            }
                        } else if let preview {
                            HStack(spacing: Tokens.Space.s2) {
                                MbIconImage(name: "users", size: 15, color: colors.main)
                                Text(verbatim: l10n.t("conversations-preview-reach"))
                                    .mbText(theme.type.caption)
                                    .foregroundStyle(colors.fg2)
                                Text(verbatim: "\(preview.uniqueReach)")
                                    .mbText(theme.type.bodyStrong)
                                    .monospacedDigit()
                                    .foregroundStyle(colors.mainText)
                                Spacer()
                                Text(verbatim: preview.moderatorLabel)
                                    .mbText(theme.type.caption)
                                    .foregroundStyle(colors.fg2)
                                    .lineLimit(1)
                            }
                            if preview.includesGuardians {
                                Text(verbatim: l10n.t("conversations-guardian-warning"))
                                    .mbText(theme.type.caption)
                                    .foregroundStyle(colors.fg2)
                            }
                        }

                        MbButton(
                            l10n.t("conversations-create-btn"),
                            variant: .primary,
                            size: .wide,
                            loading: creating,
                            enabled: canCreate
                        ) {
                            guard let preview else { return }
                            creating = true
                            Task {
                                if let created = await model.createRoom(
                                    name: name.trimmingCharacters(in: .whitespacesAndNewlines),
                                    purpose: purpose.trimmingCharacters(in: .whitespacesAndNewlines),
                                    segments: selectedSegments,
                                    previewToken: preview.previewToken,
                                    moderatorMembershipId: preview.moderatorMembershipId
                                ) {
                                    onCreated(created.id)
                                }
                                creating = false
                            }
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.vertical, Tokens.Space.s3)
                    .background(colors.raised)
                }
            }
        }
        .background(colors.raised)
        .presentationDetents([.fraction(0.9)])
        .presentationDragIndicator(.visible)
        .presentationBackground(colors.raised)
        .presentationCornerRadius(theme.radius.panel)
        .task(id: audience) {
            let segs = selectedSegments
            guard !segs.isEmpty else {
                preview = nil
                previewing = false
                return
            }
            previewing = true
            try? await Task.sleep(nanoseconds: 200_000_000)
            guard !Task.isCancelled else { return }
            preview = await model.previewRoom(segments: segs)
            previewing = false
        }
    }

    private func fieldBlock(title: String, text: Binding<String>) -> some View {
        let colors = theme.colors
        return VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: title)
                .mbText(theme.type.small)
                .foregroundStyle(colors.fg2)
            TextField("", text: text)
                .mbText(theme.type.body)
                .padding(Tokens.Space.s3)
                .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
        }
    }
}

private struct ConversationSettingsSheet: View {
    let model: ConversationsModel
    let current: ConvWire.ConversationSettings
    let onSaved: () -> Void

    @State private var groupChat: Bool
    @State private var noticeDiscussions: Bool
    @State private var reason = ""
    @State private var busy = false

    @Environment(\.dismiss) private var dismiss
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(model: ConversationsModel, current: ConvWire.ConversationSettings, onSaved: @escaping () -> Void) {
        self.model = model
        self.current = current
        self.onSaved = onSaved
        _groupChat = State(initialValue: current.groupChatEnabled)
        _noticeDiscussions = State(initialValue: current.noticeDiscussionsEnabled)
    }

    var body: some View {
        let colors = theme.colors
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    Toggle(isOn: $groupChat) {
                        Text(verbatim: l10n.t("conversations-settings-group-chat"))
                            .mbText(theme.type.body)
                            .foregroundStyle(colors.fg)
                    }
                    .tint(colors.main)

                    Toggle(isOn: $noticeDiscussions) {
                        Text(verbatim: l10n.t("conversations-settings-discussions"))
                            .mbText(theme.type.body)
                            .foregroundStyle(colors.fg)
                    }
                    .tint(colors.main)

                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: l10n.t("conversations-settings-reason"))
                            .mbText(theme.type.small)
                            .foregroundStyle(colors.fg2)
                        TextField("", text: $reason)
                            .mbText(theme.type.body)
                            .padding(Tokens.Space.s3)
                            .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                            .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                    }

                    MbButton(
                        l10n.t("action-save"),
                        variant: .primary,
                        size: .wide,
                        loading: busy,
                        enabled: !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !busy
                    ) {
                        busy = true
                        Task {
                            let ok = await model.updateSettings(
                                groupChatEnabled: groupChat,
                                noticeDiscussionsEnabled: noticeDiscussions,
                                reason: reason.trimmingCharacters(in: .whitespacesAndNewlines)
                            )
                            busy = false
                            if ok { onSaved() }
                        }
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .background(colors.bg)
            .navigationTitle(l10n.t("conversations-settings-title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l10n.t("conversations-cancel")) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium])
    }
}

private struct ConversationActionSheet: View {
    let prompt: PostActionPrompt
    let onSubmit: (_ reason: String, _ correctionText: String?) -> Void

    @State private var reason = ""
    @State private var correctionText = ""
    @Environment(\.dismiss) private var dismiss
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    private var title: String {
        switch prompt {
        case .report: l10n.t("conversations-report")
        case .hide: l10n.t("conversations-hide")
        case .correct: l10n.t("conversations-correct")
        case .roomState(_, let t): t
        }
    }

    private var reasonLabel: String {
        switch prompt {
        case .report: l10n.t("conversations-report-reason")
        case .hide: l10n.t("conversations-hide-reason")
        case .correct: l10n.t("conversations-correction-reason")
        case .roomState: l10n.t("conversations-settings-reason")
        }
    }

    private var isCorrection: Bool {
        if case .correct = prompt { return true }
        return false
    }

    private var canSubmit: Bool {
        let hasReason = !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        if isCorrection {
            return hasReason && !correctionText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }
        return hasReason
    }

    var body: some View {
        let colors = theme.colors
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s4) {
                    if case .correct(let post) = prompt {
                        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                            Text(verbatim: l10n.t("conversations-correct"))
                                .mbText(theme.type.small)
                                .foregroundStyle(colors.fg2)
                            TextField("", text: $correctionText, axis: .vertical)
                                .mbText(theme.type.body)
                                .lineLimit(2...6)
                                .padding(Tokens.Space.s3)
                                .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                                .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                                .onAppear {
                                    if correctionText.isEmpty { correctionText = post.body }
                                }
                        }
                    }

                    VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                        Text(verbatim: reasonLabel)
                            .mbText(theme.type.small)
                            .foregroundStyle(colors.fg2)
                        TextField("", text: $reason, axis: .vertical)
                            .mbText(theme.type.body)
                            .lineLimit(2...4)
                            .padding(Tokens.Space.s3)
                            .background(colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
                            .overlay(RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                    }

                    MbButton(title, variant: .primary, size: .wide, enabled: canSubmit) {
                        onSubmit(
                            reason.trimmingCharacters(in: .whitespacesAndNewlines),
                            isCorrection ? correctionText.trimmingCharacters(in: .whitespacesAndNewlines) : nil
                        )
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .background(colors.bg)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(l10n.t("conversations-cancel")) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium])
    }
}
