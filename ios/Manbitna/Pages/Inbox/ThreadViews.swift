import Inbox005
import SwiftUI

// Private threads: the family's enquiry to the office and its conversation, and the office's queue.
// Ported from `inbox/EnquiryScreen.kt`, `ThreadScreen.kt` and `OfficeThreadsScreen.kt`.

/// A row the person can pick, selected or not (Android `InboxChoice`).
struct InboxChoice: View {
    let label: String
    let selected: Bool
    var enabled = true
    let action: () -> Void

    var body: some View {
        MbListRow(primary: label, selected: selected, enabled: enabled, onTap: action)
    }
}

/// The child an enquiry is about: the one the person came from when the school still lets them ask about
/// that child, else the only child they may ask about, else nobody yet (015 FR-040).
func inboxEnquiryChild(requested: String?, options: [InboxSchemas.PersonOption]) -> String? {
    options.first { $0.id == requested }?.id ?? (options.count == 1 ? options[0].id : nil)
}

// MARK: Enquiry

/// "Message the school" (015 FR-040): a private enquiry for the selected child, opened directly, not the
/// inbox list. The child comes from the school's own list of children the person may ask about, so a
/// stale selection cannot reach another family. Sending is retry-safe: a lost answer resends with the
/// same command key.
struct EnquiryView: View {
    let env: InboxEnv
    let childId: String?
    let onBack: () -> Void
    let onOpenThread: (String) -> Void

    @State private var actions: InboxActions
    @State private var page: InboxSchemas.ThreadPage?
    @State private var chosen: String?
    @State private var text = ""
    @State private var subject = ""
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, childId: String?, onBack: @escaping () -> Void, onOpenThread: @escaping (String) -> Void) {
        self.env = env
        self.childId = childId
        self.onBack = onBack
        self.onOpenThread = onOpenThread
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-office-enquiry"), onBack: onBack, pull: false) {
            InboxFeedback(actions: actions, fallback: page == nil ? { Task { await load() } } : nil)
            if let page { form(page.questionChildren ?? []) }
        }
        .mbLoad(owner: actions, refreshable: false) { await load(); return actions.error == nil }
    }

    private func load() async {
        await actions.perform { [env] in page = try await env.service.threads(view: .mine, cursor: nil) }
    }

    @ViewBuilder private func form(_ options: [InboxSchemas.PersonOption]) -> some View {
        if options.isEmpty {
            InboxText(text: l10n.t("android-enquiry-unavailable"))
        } else {
            let selected = chosen.flatMap { id in options.first { $0.id == id }?.id } ?? inboxEnquiryChild(requested: childId, options: options)
            if options.count > 1 {
                MbRadioGroup(
                    legend: l10n.t("android-enquiry-about"), options: options.map { MbOption(id: $0.id, label: $0.label) },
                    selectedId: selected, enabled: !actions.busy
                ) { chosen = $0 }
            } else {
                InboxText(text: l10n.t("android-enquiry-about-one", options[0].label))
            }
            InboxTitleField(text: $subject, enabled: !actions.busy)
            MbTextArea(label: l10n.t("inbox-post"), text: $text, maxChars: 4000, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-send"),
                enabled: !actions.busy && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && selected != nil
            ) {
                let input = InboxSchemas.ThreadInput(title: subject.isEmpty ? nil : subject, kind: .officeEnquiry, childId: selected, body: text)
                actions.write { [env] key in
                    let thread = try await env.service.startThread(input, key: key)
                    text = ""
                    subject = ""
                    onOpenThread(thread.id)
                }
            }
        }
    }
}

// MARK: One thread

struct ThreadView: View {
    let env: InboxEnv
    let id: String
    let review: Bool
    let initialCanAssign: Bool
    let onBack: () -> Void
    /// The notice this thread answers.
    var onNotice: (String) -> Void = { _ in }

    @State private var assigning = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        if review {
            InboxPage(title: l10n.t("inbox-thread"), onBack: onBack) {
                ThreadReview(env: env, id: id)
                if initialCanAssign { InboxButton(l10n.t("inbox-assign")) { assigning = true } }
            }
            .sheet(isPresented: $assigning) {
                AssignSheet(env: env, id: id, current: nil) { assigning = false; onBack() }.mbSheetRoot()
            }
        } else {
            ThreadConversation(env: env, id: id, onAssigned: onBack, onNotice: onNotice)
        }
    }
}

/// `entries` come newest first and read oldest first. What happened to the thread is a small line between the messages.
private struct ThreadEntries: View {
    let entries: [InboxSchemas.ThreadEntry]

    @WrittenDates private var dates
    @Environment(\.l10n) private var l10n

    var body: some View {
        // The opening shares its moment with the first message.
        let ordered = Array(entries.reversed().enumerated()).sorted {
            ($0.element.at, $0.element.kind == .opened ? 0 : 1, $0.offset) < ($1.element.at, $1.element.kind == .opened ? 0 : 1, $1.offset)
        }
        ForEach(ordered, id: \.offset) { index, entry in
            if let kind = kindLabel(entry.kind) {
                InboxCaption(text: [kind, entry.actor, dates.moment(entry.at), entry.text ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
            } else {
                MbThread(
                    messages: [MbThreadMessage(
                        id: "\(index)", author: entry.actor, role: "", time: dates.moment(entry.at), body: entry.text ?? "", isMine: entry.mine == true
                    )],
                    notSentLabel: ""
                )
            }
        }
    }

    private func kindLabel(_ kind: InboxSchemas.ThreadEntry.KindPayload) -> String? {
        switch kind {
        case .message: nil
        case .reviewed: l10n.t("inbox-thread-reviewed")
        case .assigned: l10n.t("inbox-thread-assigned")
        case .resolved: l10n.t("inbox-thread-resolved")
        case .opened: l10n.t("inbox-thread-opened")
        }
    }
}

/// A director or administrator reads a thread they are not part of: the reason is recorded first, one
/// page per reason.
private struct ThreadReview: View {
    let env: InboxEnv
    let id: String

    @State private var actions: InboxActions
    @State private var page: InboxSchemas.ThreadDetail?
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String) {
        self.env = env
        self.id = id
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        InboxFeedback(actions: actions)
        if let page { ThreadEntries(entries: page.items) }
        if page == nil || page?.nextCursor != nil {
            MbTextArea(label: l10n.t("inbox-review-reason"), text: $reason, maxChars: 500, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-review"), enabled: !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !actions.busy
            ) {
                let input = InboxSchemas.Review(reason: reason, cursor: page?.nextCursor)
                actions.write { [env, id] key in
                    page = try await env.service.review(id, input, key: key)
                    reason = ""
                }
            }
        }
    }
}

/// A thread and the message being written. The text leaves the box only once the school has it.
@Observable @MainActor
final class ThreadModel {
    private(set) var detail: InboxSchemas.ThreadDetail?
    private(set) var extras: [InboxSchemas.ThreadEntry] = []
    private(set) var cursor: String?
    var text = ""
    /// Reading; said at the top, where the older messages are.
    let actions: InboxActions
    /// Writing; said beside the message field, as the page is scrolled to its end.
    let writing: InboxActions
    @ObservationIgnored private let id: String
    @ObservationIgnored private let service: any InboxService

    init(id: String, service: any InboxService, onFailure: @escaping @MainActor (APIError) -> Void = { _ in }) {
        self.id = id
        self.service = service
        actions = InboxActions(onFailure: onFailure)
        writing = InboxActions(onFailure: onFailure)
    }

    /// Newest first, as the school sends them.
    var entries: [InboxSchemas.ThreadEntry] { (detail?.items ?? []) + extras }

    func load() async { await actions.perform { [self] in try await refresh() } }

    func older() async {
        guard let next = cursor else { return }
        await actions.perform { [self] in
            let page = try await service.thread(id, cursor: next)
            extras += page.items
            cursor = page.nextCursor
        }
    }

    func send() async {
        let input = InboxSchemas.Message(body: text)
        await writing.performWrite { [self] key in
            _ = try await service.message(id, input, key: key)
            text = ""
            try await refresh()
        }
    }

    func resolve() async {
        await writing.performWrite { [self] key in
            _ = try await service.resolve(id, key: key)
            try await refresh()
        }
    }

    private func refresh() async throws(APIError) {
        let first = try await service.thread(id, cursor: nil)
        detail = first
        extras = []
        cursor = first.nextCursor
    }
}

/// A thread as a conversation (005 FR-043): who it is with, the oldest message at the top, the message field at the foot.
private struct ThreadConversation: View {
    let env: InboxEnv
    let onAssigned: () -> Void
    let onNotice: (String) -> Void
    private let id: String

    @State private var model: ThreadModel
    @State private var menu = false
    @State private var assigning = false
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(env: InboxEnv, id: String, onAssigned: @escaping () -> Void, onNotice: @escaping (String) -> Void) {
        self.env = env
        self.id = id
        self.onAssigned = onAssigned
        self.onNotice = onNotice
        _model = State(initialValue: ThreadModel(id: id, service: env.service, onFailure: env.onFailure))
    }

    private var thread: InboxSchemas.ThreadSummary? { model.detail?.thread }

    private var more: [MbDataAction] {
        var all: [MbDataAction] = []
        if thread?.canAssign == true, env.office { all.append(MbDataAction(label: l10n.t("inbox-assign"), icon: "users") { assigning = true }) }
        if thread?.canResolve == true { all.append(MbDataAction(label: l10n.t("inbox-resolve"), icon: "check") { Task { await model.resolve() } }) }
        return all
    }

    var body: some View {
        VStack(spacing: 0) {
            GeometryReader { page in
                ScrollView {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        InboxFeedback(actions: model.actions, fallback: model.detail == nil ? { Task { await model.load() } } : nil)
                        if let thread { header(thread) }
                        ThreadEntries(entries: model.entries)
                    }
                    .padding(Tokens.Space.s4)
                    // A short thread starts at the top.
                    .frame(maxWidth: .infinity, minHeight: page.size.height, alignment: .topLeading)
                }
                // The newest message is what the person came for.
                .defaultScrollAnchor(.bottom)
                .scrollDismissesKeyboard(.interactively)
            }
            VStack(spacing: Tokens.Space.s2) {
                InboxFeedback(actions: model.writing)
                if thread?.canReply == true {
                    MbComposer(text: $model.text, label: l10n.t("inbox-post"), sendLabel: l10n.t("inbox-send"), enabled: !model.writing.busy) {
                        Task { await model.send() }
                    }
                }
            }
            .padding(.horizontal, Tokens.Space.s3).padding(.vertical, Tokens.Space.s2)
        }
        .background(theme.colors.bg)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) {
                VStack(spacing: 0) {
                    Text(verbatim: thread?.label ?? l10n.t("inbox-thread")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        .accessibilityAddTraits(.isHeader)
                    if let detail = thread?.detail, !detail.isEmpty {
                        Text(verbatim: detail).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
                    }
                }
                .lineLimit(1)
            }
            if !more.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { menu = true } label: { MbIconImage(name: "ellipsis-vertical", color: theme.colors.mainText) }
                        .accessibilityLabel(l10n.t("nav-more")).accessibilityIdentifier("thread.more")
                }
            }
        }
        .mbBottomSheet(isPresented: $menu, title: l10n.t("nav-more")) {
            MbRowMenu(row: MbDataRow(id: "", title: "", menu: more)) { menu = false }
        }
        .sheet(isPresented: $assigning) {
            AssignSheet(env: env, id: id, current: thread?.assignee) { assigning = false; onAssigned() }.mbSheetRoot()
        }
        .mbLoad(owner: model) { await model.load(); return model.actions.error == nil }
    }

    @ViewBuilder private func header(_ thread: InboxSchemas.ThreadSummary) -> some View {
        if let notice = thread.noticeId {
            MbLink(l10n.t("inbox-thread-from-notice", thread.subject ?? "")) { onNotice(notice) }
        }
        if thread.state != .open { InboxCaption(text: thread.state.title(l10n)) }
        if model.cursor != nil {
            InboxButton(l10n.t("inbox-thread-older"), enabled: !model.actions.busy) { Task { await model.older() } }
        } else if thread.sentByViewer == true {
            InboxCaption(text: thread.counterpart.map { l10n.t("inbox-thread-sent-person", $0) } ?? l10n.t("inbox-thread-sent-office"))
        }
    }
}

/// FR-015: who is in charge now, then the staff. Nobody is chosen before the person chooses, and the person already in
/// charge is not a choice.
private struct AssignSheet: View {
    let env: InboxEnv
    let id: String
    let current: InboxSchemas.ThreadAssignee?
    let onAssigned: () -> Void

    @State private var actions: InboxActions
    @State private var assignee: (id: String, name: String)?
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, current: InboxSchemas.ThreadAssignee?, onAssigned: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.current = current
        self.onAssigned = onAssigned
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        InboxFormSheet(title: l10n.t("inbox-assignee")) {
            if let current { InboxText(text: l10n.t("inbox-current-assignee", current.name)) }
            InboxFeedback(actions: actions)
            InboxOptionsView(env: env, kind: .staff) { options in
                ForEach(options.staff.filter { $0.membershipId != current?.membershipId }, id: \.membershipId) { member in
                    InboxChoice(label: member.label, selected: assignee?.id == member.membershipId, enabled: !actions.busy) {
                        assignee = (member.membershipId, member.label)
                    }
                }
            }
        } buttons: {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
            MbButton(l10n.t("inbox-assign"), size: .wide, enabled: assignee != nil && !actions.busy) {
                guard let assignee else { return }
                actions.write { [env, id, inviter, l10n, onAssigned] key in
                    _ = try await env.service.assign(id, InboxSchemas.Assignment(membershipId: assignee.id), key: key)
                    inviter?.toast.show(l10n.t("inbox-thread-reassigned", assignee.name))
                    onAssigned()
                }
            }
            .accessibilityIdentifier("thread.assign")
        }
    }
}

/// A form of the inbox in a sheet: its fields scroll, its buttons are one row at the foot.
struct InboxFormSheet<Content: View, Buttons: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @ViewBuilder let buttons: Buttons
    @Environment(\.mbTheme) private var theme

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ScrollView {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) { content }
                        .padding(Tokens.Space.s4)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .scrollDismissesKeyboard(.interactively)
                MbHairline()
                MbButtonRow { buttons }.padding(Tokens.Space.s4)
            }
            .background(theme.colors.raised)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
        }
        .presentationDragIndicator(.visible)
    }
}

// MARK: The office's threads

/// The private threads as the one data view (046); the office's views come with the answer.
struct OfficeThreadsView: View {
    /// «أحتاج تسليمها»: threads whose holder left; the server names nobody in it until it is claimed or reviewed.
    static let handover = "handover"

    let env: InboxEnv
    let startView: String?
    /// Thread id, whether it opens as an audited review, whether the person may assign it.
    let open: (String, Bool, Bool) -> Void

    @State private var view: String?
    @State private var children: [InboxSchemas.PersonOption] = []
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, startView: String?, open: @escaping (String, Bool, Bool) -> Void) {
        self.env = env
        self.startView = startView
        self.open = open
        _view = State(initialValue: startView)
    }

    var body: some View {
        RowsView(
            source: env.queue, path: "threads", printPath: "/inbox/threads/print", title: l10n.t("inbox-threads"),
            emptyText: l10n.t("inbox-no-threads"), startView: startView, header: AnyView(header), onState: { view = $0.view },
            onOpen: { open($0, view == Self.handover, view == Self.handover) }
        )
        .navigationTitle(l10n.t("inbox-threads"))
        .navigationBarTitleDisplayMode(.inline)
        .task {
            // Whom an enquiry may be about; a teacher chooses a family in the form instead.
            guard env.role != "teacher" else { return }
            do throws(APIError) {
                children = try await env.service.threads(view: .mine, cursor: nil).questionChildren ?? []
            } catch {
                env.onFailure(error)
            }
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if env.office { ReviewByReference { open($0, true, false) } }
            if view == nil, !children.isEmpty || env.role == "teacher" {
                NewThreadForm(env: env, children: children, teacher: env.role == "teacher") { open($0, false, false) }
            }
        }
        .padding(.vertical, Tokens.Space.s3)
    }
}

private struct ReviewByReference: View {
    let onSelected: (String) -> Void

    @State private var expanded = false
    @State private var reference = ""
    @Environment(\.l10n) private var l10n

    /// The thread id typed, when it is one.
    private var id: String? {
        let trimmed = reference.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let uuid = UUID(uuidString: trimmed), uuid.uuidString.caseInsensitiveCompare(trimmed) == .orderedSame else { return nil }
        return uuid.uuidString.lowercased()
    }

    var body: some View {
        InboxButton(l10n.t("inbox-review-reference")) { expanded.toggle() }
        if expanded {
            MbTextField(label: l10n.t("inbox-thread-reference"), text: $reference, kind: .ltr)
            InboxButton(l10n.t("action-continue"), enabled: id != nil) {
                if let id { onSelected(id) }
            }
        }
    }
}

/// A new private enquiry to the office, or (for a teacher) a message to a child's guardian.
private struct NewThreadForm: View {
    let env: InboxEnv
    let children: [InboxSchemas.PersonOption]
    let teacher: Bool
    let onSent: (String) -> Void

    @State private var composing = false
    @State private var actions: InboxActions
    @State private var child: String?
    @State private var family: InboxSchemas.FamilyOption?
    @State private var text = ""
    @State private var subject = ""
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, children: [InboxSchemas.PersonOption], teacher: Bool, onSent: @escaping (String) -> Void) {
        self.env = env
        self.children = children
        self.teacher = teacher
        self.onSent = onSent
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    private var title: String { l10n.t(teacher ? "inbox-contact-guardian" : "inbox-office-enquiry") }
    private var selected: String? {
        teacher ? family?.child.id : (child ?? (children.count == 1 ? children[0].id : nil))
    }

    var body: some View {
        InboxButton(title) { composing.toggle() }
        if composing {
            InboxHeading(text: title)
            InboxFeedback(actions: actions)
            if teacher {
                InboxOptionsView(env: env, kind: .families) { options in
                    ForEach(options.families, id: \.child.id) { choice in
                        InboxChoice(
                            label: "\(choice.child.label) · \(choice.guardian.label)", selected: family == choice
                        ) { family = choice }
                    }
                }
            } else {
                ForEach(children, id: \.id) { choice in
                    InboxChoice(label: choice.label, selected: selected == choice.id) { child = choice.id }
                }
            }
            InboxTitleField(text: $subject, enabled: !actions.busy)
            MbTextArea(label: l10n.t("inbox-post"), text: $text, maxChars: 4000, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-send"),
                enabled: !actions.busy && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && selected != nil
            ) {
                let input = InboxSchemas.ThreadInput(
                    title: subject.isEmpty ? nil : subject, kind: teacher ? .teacherContact : .officeEnquiry, childId: selected, guardianId: family?.guardian.id, body: text
                )
                actions.write { [env, onSent] key in onSent(try await env.service.startThread(input, key: key).id) }
            }
        }
    }
}

/// 050 FR-019, FR-022: the optional title, with the warning that it is read on lock screens.
struct InboxTitleField: View {
    @Binding var text: String
    var enabled = true
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbTextField(
            label: l10n.t("item-title-label"),
            text: Binding(get: { text }, set: { text = String($0.prefix(120)) }),
            help: l10n.t("item-title-hint"), enabled: enabled
        )
    }
}
