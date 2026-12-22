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
            MbTextArea(label: l10n.t("inbox-post"), text: $text, maxChars: 4000, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-send"),
                enabled: !actions.busy && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && selected != nil
            ) {
                let input = InboxSchemas.ThreadInput(kind: .officeEnquiry, childId: selected, body: text)
                actions.write { [env] key in
                    let thread = try await env.service.startThread(input, key: key)
                    text = ""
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

    @Environment(\.l10n) private var l10n

    var body: some View {
        InboxPage(title: l10n.t("inbox-thread"), onBack: onBack) {
            if review {
                ThreadReview(env: env, id: id)
                if initialCanAssign { AssignmentForm(env: env, id: id, onAssigned: onBack) }
            } else {
                ThreadConversation(env: env, id: id, onAssigned: onBack)
            }
        }
    }
}

/// The entries of a thread: what was said, and what happened (reviewed, assigned, resolved).
private struct ThreadEntries: View {
    let entries: [InboxSchemas.ThreadEntry]
    let timezone: String

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        let clock = InboxClock(zone: timezone, language: l10n.language, digits: digits)
        let colors = theme.colors
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        VStack(spacing: Tokens.Space.s3) {
            ForEach(Array(entries.enumerated()), id: \.offset) { _, entry in
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    if let kind = kindLabel(entry.kind) {
                        Text(verbatim: kind).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                            .accessibilityAddTraits(.isHeader)
                    }
                    Text(verbatim: [entry.actor, clock.string(entry.at)].filter { !$0.isEmpty }.joined(separator: " · "))
                        .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                    if let text = entry.text {
                        Text(verbatim: text).mbText(theme.type.body).foregroundStyle(colors.fg)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .environment(\.layoutDirection, mbContentDirection(of: text, fallback: direction))
                    }
                }
                .padding(Tokens.Space.s3)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(entry.kind == .message ? colors.surface : colors.mainTint, in: shape)
                .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
                .accessibilityElement(children: .combine)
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
        if let page { ThreadEntries(entries: page.items, timezone: env.timezone) }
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

private struct ThreadConversation: View {
    let env: InboxEnv
    let id: String
    let onAssigned: () -> Void

    @State private var actions: InboxActions
    @State private var detail: InboxSchemas.ThreadDetail?
    @State private var extras: [InboxSchemas.ThreadEntry] = []
    @State private var cursor: String?
    @State private var text = ""
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, onAssigned: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.onAssigned = onAssigned
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: actions, fallback: detail == nil ? { Task { await load() } } : nil)
            if let detail {
                let thread = detail.thread
                InboxText(text: thread.state.title(l10n))
                ThreadEntries(entries: detail.items + extras, timezone: env.timezone)
                if let next = cursor {
                    InboxButton(l10n.t("inbox-more"), enabled: !actions.busy) {
                        actions.run { [env, id] in
                            let page = try await env.service.thread(id, cursor: next)
                            extras += page.items
                            cursor = page.nextCursor
                        }
                    }
                }
                if thread.canReply {
                    MbComposer(text: $text, label: l10n.t("inbox-post"), sendLabel: l10n.t("inbox-send"), enabled: !actions.busy) {
                        let input = InboxSchemas.Message(body: text)
                        actions.write { [env, id] key in
                            _ = try await env.service.message(id, input, key: key)
                            text = ""
                            try await refresh()
                        }
                    }
                }
                if thread.canAssign && env.office { AssignmentForm(env: env, id: id, onAssigned: onAssigned) }
                if thread.canResolve {
                    InboxButton(l10n.t("inbox-resolve"), enabled: !actions.busy) {
                        actions.write { [env, id] key in
                            _ = try await env.service.resolve(id, key: key)
                            try await refresh()
                        }
                    }
                }
            }
        }
        .mbLoad(owner: actions) { await load(); return actions.error == nil }
    }

    private func load() async {
        await actions.perform { try await refresh() }
    }

    private func refresh() async throws(APIError) {
        let first = try await env.service.thread(id, cursor: nil)
        detail = first
        extras = []
        cursor = first.nextCursor
    }
}

/// Hands an office thread to another member of staff (director or administrator, triage or backup).
private struct AssignmentForm: View {
    let env: InboxEnv
    let id: String
    let onAssigned: () -> Void

    @State private var actions: InboxActions
    @State private var selecting = false
    @State private var assignee: String?
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, onAssigned: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.onAssigned = onAssigned
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        InboxFeedback(actions: actions)
        if !selecting {
            InboxButton(l10n.t("inbox-assign"), enabled: !actions.busy) { selecting = true }
        } else {
            InboxHeading(text: l10n.t("inbox-assignee"))
            InboxOptionsView(env: env, kind: .staff) { options in
                ForEach(options.staff, id: \.membershipId) { member in
                    InboxChoice(label: member.label, selected: assignee == member.membershipId, enabled: !actions.busy) {
                        assignee = member.membershipId
                    }
                }
            }
            InboxButton(l10n.t("inbox-assign"), enabled: assignee != nil && !actions.busy) {
                guard let assignee else { return }
                let input = InboxSchemas.Assignment(membershipId: assignee)
                actions.write { [env, id, onAssigned] key in
                    _ = try await env.service.assign(id, input, key: key)
                    onAssigned()
                }
            }
        }
    }
}

// MARK: The office's threads

struct OfficeThreadsView: View {
    let env: InboxEnv
    @Binding var view: InboxThreadView
    let onBack: () -> Void
    /// Thread id, whether it opens as an audited review, whether the person may assign it.
    let open: (String, Bool, Bool) -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        InboxPage(title: l10n.t("inbox-threads"), onBack: onBack) {
            if env.office {
                ForEach(InboxThreadView.allCases, id: \.self) { choice in
                    InboxChoice(label: l10n.t(choice.titleKey), selected: view == choice) { view = choice }
                }
                ReviewByReference { open($0, true, false) }
            }
            ThreadList(env: env, view: view, open: open).id(view)
        }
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

private struct ThreadList: View {
    let env: InboxEnv
    let view: InboxThreadView
    let open: (String, Bool, Bool) -> Void

    @State private var pager: InboxPager<InboxSchemas.ThreadSummary>
    @State private var box: ChildrenBox
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(env: InboxEnv, view: InboxThreadView, open: @escaping (String, Bool, Bool) -> Void) {
        self.env = env
        self.view = view
        self.open = open
        let children = ChildrenBox()
        _pager = State(initialValue: InboxPager(
            actions: InboxActions(onFailure: env.onFailure), identity: { $0.id }
        ) { cursor in
            let page = try await env.service.threads(view: view, cursor: cursor)
            if cursor == nil { children.value = page.questionChildren ?? [] }
            return (page.items, page.nextCursor)
        })
        _box = State(initialValue: children)
    }

    var body: some View {
        let clock = InboxClock(zone: env.timezone, language: l10n.language, digits: digits)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await pager.reload() } })
            if pager.loaded {
                if pager.items.isEmpty { InboxText(text: l10n.t("inbox-no-threads")) }
                VStack(spacing: 0) {
                    ForEach(pager.items, id: \.id) { thread in
                        MbListRow(
                            primary: thread.label,
                            secondary: [thread.state.title(l10n), clock.string(thread.updatedAt)].joined(separator: " · "),
                            onTap: { open(thread.id, view == .handover, thread.canAssign) }
                        )
                        .accessibilityIdentifier("inbox.thread")
                    }
                }
                InboxMoreButton(pager: pager)
                if view == .mine, !box.value.isEmpty || env.role == "teacher" {
                    NewThreadForm(env: env, children: box.value, teacher: env.role == "teacher") { open($0, false, false) }
                }
            }
        }
        .mbLoad(owner: pager) { await pager.reload(); return pager.actions.error == nil }
    }
}

/// The first page's `questionChildren`, kept beside the pager that fetched them.
@MainActor
private final class ChildrenBox {
    var value: [InboxSchemas.PersonOption] = []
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
            MbTextArea(label: l10n.t("inbox-post"), text: $text, maxChars: 4000, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-send"),
                enabled: !actions.busy && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && selected != nil
            ) {
                let input = InboxSchemas.ThreadInput(
                    kind: teacher ? .teacherContact : .officeEnquiry, childId: selected, guardianId: family?.guardian.id, body: text
                )
                actions.write { [env, onSent] key in onSent(try await env.service.startThread(input, key: key).id) }
            }
        }
    }
}
