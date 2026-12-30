import QuickLook
import Inbox005
import Observation
import SwiftUI

// The notice and its three side screens: recipient status, history with corrections and archive.
// Ported from `inbox/NoticeScreen.kt`, `NoticeStatusScreen.kt`, `NoticeHistoryScreen.kt`.

/// One notice on screen. It keeps the rule of 015 FR-026: reading the notice records nothing; the
/// opening is recorded when the notice is actually displayed to its recipient (the screen is showing and
/// the app is in the foreground), once per version, independently of acknowledging. A list row, a
/// prefetch or a preview never reaches this model.
@Observable @MainActor
final class NoticeModel {
    let id: String
    private(set) var detail: InboxSchemas.NoticeDetail?
    /// Loading the notice.
    let load: InboxActions
    /// Acknowledging and writing.
    let actions: InboxActions
    /// The version whose opening the school confirmed: a reload or a return to the screen never sends it again.
    private(set) var openedSequence: Int?
    @ObservationIgnored private var sending: Int?
    @ObservationIgnored private var displayed = false
    @ObservationIgnored private let service: any InboxService

    init(id: String, service: any InboxService, onFailure: @escaping @MainActor (APIError) -> Void = { _ in }) {
        self.id = id
        self.service = service
        load = InboxActions(onFailure: onFailure)
        actions = InboxActions(onFailure: onFailure)
    }

    /// Reads the notice (no receipt), then records the opening if it is on screen.
    func reload() async {
        await load.perform { [self] in
            detail = try await service.notice(id)
        }
        await recordOpeningIfDisplayed()
    }

    /// The screen shows (or stops showing) the notice to the person.
    func setDisplayed(_ shown: Bool) async {
        displayed = shown
        await recordOpeningIfDisplayed()
    }

    /// One deliberate acknowledgement of the current version; the school records a missing opening
    /// in the same step, so this never calls `opened` itself.
    func acknowledge() async {
        guard let sequence = detail?.item.sequence else { return }
        await actions.performWrite { [self] key in
            _ = try await service.acknowledge(id, sequence: sequence, key: key)
            detail = try await service.notice(id)
        }
    }

    /// FR-042: a private reply. True once the school has it, with its thread; a failure keeps what was typed.
    func reply(_ input: InboxSchemas.ThreadInput) async -> String? {
        var thread: String?
        await actions.performWrite { [self] key in
            thread = try await service.startThread(input, key: key).id
            // The notice then offers the conversation instead of an empty form.
            if let fresh = try? await service.notice(id) { detail = fresh }
        }
        return thread
    }

    private func recordOpeningIfDisplayed() async {
        guard displayed, let detail, detail.canOpen == true else { return }
        let sequence = detail.item.sequence
        guard openedSequence != sequence, sending != sequence else { return }
        sending = sequence
        defer { sending = nil }
        do throws(APIError) {
            _ = try await service.opened(id, sequence: sequence, key: InboxActions.commandKey())
            openedSequence = sequence
            self.detail = try await service.notice(id)
        } catch {
            // Unconfirmed: it is sent again the next time the notice is on screen.
        }
    }
}

struct NoticeView: View {
    let env: InboxEnv
    let id: String
    let onBack: () -> Void
    let onHistory: () -> Void
    let onStatus: () -> Void
    let onThread: (String) -> Void
    /// The action of a reported absence's notice (005 FR-028).
    let onOpenCoverDesk: (_ date: String) -> Void

    @State private var model: NoticeModel
    @State private var appeared = false
    @State private var reply = ReplyDraft()
    @State private var form: Form?
    @WrittenDates private var dates
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        env: InboxEnv, id: String, onBack: @escaping () -> Void, onHistory: @escaping () -> Void,
        onStatus: @escaping () -> Void, onThread: @escaping (String) -> Void,
        onOpenCoverDesk: @escaping (_ date: String) -> Void = { _ in }
    ) {
        self.env = env
        self.id = id
        self.onOpenCoverDesk = onOpenCoverDesk
        self.onBack = onBack
        self.onHistory = onHistory
        self.onStatus = onStatus
        self.onThread = onThread
        _model = State(initialValue: NoticeModel(id: id, service: env.service, onFailure: env.onFailure))
    }

    private var showing: Bool { appeared && scenePhase == .active }

    private enum Form: String, Identifiable {
        case reply, correct, archive
        var id: String { rawValue }
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-notice"), onBack: onBack) {
            if model.load.error?.isNoLongerAvailable == true {
                MbEmptyState(text: l10n.t("inbox-no-longer-available"), icon: "lock")
            } else {
                InboxFeedback(actions: model.load, fallback: { Task { await model.reload() } })
            }
            if let detail = model.detail {
                // The page already keeps the notice off its edges.
                MbNotice(notice: data(detail)).padding(-Tokens.Space.s4)
                if let author = detail.item.author { InboxCaption(text: l10n.t("inbox-written-by", author)) }
                if let action = detail.action {
                    InboxButton(l10n.t("home-open-cover-desk"), enabled: !model.actions.busy) { onOpenCoverDesk(action.date) }
                }
                InboxFeedback(actions: model.actions)
                buttons(detail)
            }
        }
        .mbLoad(owner: model) { await model.reload(); return model.load.error == nil }
        .onAppear { appeared = true }
        .onDisappear { appeared = false }
        .task(id: showing) { await model.setDisplayed(showing) }
        .sheet(item: $form) { form in
            if let detail = model.detail { sheet(form, detail).mbSheetRoot() }
        }
    }

    @ViewBuilder private func sheet(_ form: Form, _ detail: InboxSchemas.NoticeDetail) -> some View {
        switch form {
        case .reply:
            ReplySheet(model: model, draft: $reply) { thread in
                self.form = nil
                onThread(thread)
            }
        case .correct: CorrectionSheet(env: env, detail: detail) { changed() }
        case .archive: ArchiveSheet(env: env, detail: detail) { changed() }
        }
    }

    private func changed() {
        form = nil
        Task { await model.reload() }
    }

    /// One row: what this person does with the notice, the rest behind «⋮» (FR-044).
    @ViewBuilder private func buttons(_ detail: InboxSchemas.NoticeDetail) -> some View {
        let history = MbDataAction(label: l10n.t("inbox-history"), icon: "clock", action: onHistory)
        let more = [history]
            + (detail.canCorrect == true ? [MbDataAction(label: l10n.t("inbox-correct-short"), icon: "pencil") { form = .correct }] : [])
            + (detail.canArchive == true ? [MbDataAction(label: l10n.t("inbox-archive-short"), icon: "inbox", danger: true) { form = .archive }] : [])
        let status = detail.canViewStatus == true
        if !status, !detail.offersReply, !detail.canAcknowledge {
            MbButtonRow {
                ForEach(more, id: \.label) { MbButton($0.label, variant: .secondary, size: .wide, action: $0.action) }
            }
        } else {
            MbButtonRow(more: more) {
                if status { MbButton(l10n.t("inbox-recipient-status"), variant: .secondary, size: .wide, action: onStatus) }
                if let thread = detail.onlyThread {
                    MbButton(l10n.t("inbox-open-thread"), variant: .secondary, size: .wide) { onThread(thread) }
                        .accessibilityIdentifier("notice.thread")
                } else if detail.offersReply {
                    MbButton(l10n.t("inbox-private-reply"), variant: .secondary, size: .wide) { form = .reply }
                        .accessibilityIdentifier("notice.reply")
                }
                if detail.canAcknowledge {
                    MbButton(l10n.t("inbox-acknowledge"), size: .wide, enabled: !model.actions.busy) { acknowledge() }
                }
            }
        }
    }

    private func acknowledge() {
        guard !model.actions.busy else { return }
        Task { await model.acknowledge() }
    }

    private func data(_ detail: InboxSchemas.NoticeDetail) -> MbNoticeData {
        let item = detail.item
        return MbNoticeData(
            id: item.id, sender: item.attribution.label, title: item.title ?? "", time: dates.moment(item.publishedAt),
            body: detail.body, chips: item.classLabels + item.badges(l10n),
            unread: false, important: item.flags.important, pinned: item.pinned == true,
            correctionNote: nil, requiresAck: false,
            acknowledgedAt: item.state == .acknowledged ? l10n.t("inbox-acknowledged") : nil
        )
    }
}

extension InboxSchemas.NoticeDetail {
    /// Whom a private reply may be about; an employee's reply to the office is about nobody.
    var offersReply: Bool { !replyChildren.isEmpty || canReplyToOfficeWithoutChild }

    /// The conversation that already answers this notice about `child` (FR-042).
    func thread(about child: String?) -> String? { (replyThreads ?? []).first { $0.childId == child }?.threadId }

    /// That conversation, when the reply can only be about one child, or about none.
    var onlyThread: String? {
        guard offersReply, replyChildren.count < 2 else { return nil }
        return thread(about: replyChildren.first?.id)
    }
}

/// A private reply being written. It is kept while the notice is open, so closing the sheet loses nothing.
struct ReplyDraft: Equatable {
    var child: String?
    var title = ""
    var body = ""
}

/// «ردّ خاص»: the child when there are several, then the message.
private struct ReplySheet: View {
    let model: NoticeModel
    @Binding var draft: ReplyDraft
    let onThread: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @Environment(\.l10n) private var l10n

    var body: some View {
        if let detail = model.detail {
            let children = detail.replyChildren
            let child = draft.child ?? (children.count == 1 ? children[0].id : nil)
            let existing = child.flatMap { detail.thread(about: $0) }
            let busy = model.actions.busy
            InboxFormSheet(title: l10n.t("inbox-private-reply")) {
                if children.count > 1 {
                    MbRadioGroup(
                        legend: l10n.t("inbox-col-pupil"), options: children.map { MbOption(id: $0.id, label: $0.label) },
                        selectedId: child, enabled: !busy
                    ) { draft.child = $0 }
                }
                if existing == nil {
                    InboxTitleField(text: $draft.title, enabled: !busy)
                    MbTextArea(label: l10n.t("inbox-post"), text: $draft.body, maxChars: 4000, enabled: !busy)
                    InboxFeedback(actions: model.actions)
                }
            } buttons: {
                MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
                if let existing {
                    MbButton(l10n.t("inbox-open-thread"), size: .wide) { onThread(existing) }
                } else {
                    MbButton(
                        l10n.t("inbox-send"), size: .wide,
                        enabled: !busy && !draft.body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && (child != nil || children.isEmpty)
                    ) {
                        let input = InboxSchemas.ThreadInput(
                            title: draft.title.isEmpty ? nil : draft.title, kind: .noticeReply, noticeId: model.id, childId: child, body: draft.body
                        )
                        Task {
                            guard let thread = await model.reply(input) else { return }
                            draft = ReplyDraft()
                            onThread(thread)
                        }
                    }
                    .accessibilityIdentifier("reply.send")
                }
            }
        }
    }
}

// MARK: Recipient status

/// What the school counted for the views of a notice's recipients, and the view asked for.
@Observable @MainActor
private final class RecipientViews {
    var view = "unopened"
    var q = ""
    var counts: [String: Int] = [:]
    var total: Int?
}

struct NoticeStatusView: View {
    let env: InboxEnv
    let id: String
    let onBack: () -> Void

    @State private var pager: InboxPager<InboxSchemas.RecipientStatus>
    @State private var shown: RecipientViews
    @State private var listState = MbDataViewState()
    @State private var printing = DirectoryPrintModel()
    @State private var notice: InboxSchemas.NoticeDetail?
    @State private var reminded = false
    @Environment(\.inviter) private var inviter
    @Environment(\.schoolDigits) private var digits
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, onBack: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.onBack = onBack
        let actions = InboxActions(onFailure: env.onFailure)
        let shown = RecipientViews()
        _shown = State(initialValue: shown)
        _pager = State(initialValue: InboxPager(actions: actions, identity: { $0.id }) { cursor in
            let page = try await env.service.recipients(id, cursor: cursor, view: shown.view, q: shown.q)
            shown.counts = Dictionary((page.views ?? []).map { ($0.key, $0.count) }, uniquingKeysWith: { first, _ in first })
            shown.total = page.total
            return (page.items, page.nextCursor)
        })
    }

    var body: some View {
        Group {
            if pager.loaded {
                list
            } else {
                InboxPage {
                    InboxFeedback(actions: pager.actions, fallback: { Task { await load() } })
                }
            }
        }
        .navigationTitle(l10n.t("inbox-recipient-status"))
        .navigationBarTitleDisplayMode(.inline)
        .mbLoad(owner: pager) { await load(); return pager.actions.error == nil }
        .onChange(of: listState.view) { _, view in
            shown.view = view ?? "unopened"
            Task { await pager.reload() }
        }
        .onChange(of: listState.q) { _, q in
            shown.q = q
            Task { await pager.reload() }
        }
    }

    private var list: some View {
        MbDataView(
            state: $listState,
            rows: pager.items.map { MbDataRow(id: $0.id, title: $0.label, second: ([stateLabel($0.state), ($0.pupils ?? []).joined(separator: "، ")]).filter { !$0.isEmpty }.joined(separator: " · ")) },
            total: shown.total ?? pager.items.count, emptyText: l10n.t("inbox-no-recipients"),
            views: [
                MbViewTab(key: "unopened", label: l10n.t("inbox-not-opened"), count: shown.counts["unopened"] ?? 0),
                MbViewTab(key: "opened", label: l10n.t("inbox-opened"), count: shown.counts["opened"] ?? 0),
                MbViewTab(key: "all", label: l10n.t("dv-all"), count: shown.counts["all"] ?? 0),
            ],
            searchLabel: l10n.t("inbox-search-recipients"),
            onLoadMore: { Task { await pager.more() } },
            bulk: [],
            printTitle: l10n.t("inbox-recipient-status"),
            onPrint: { printed in
                var state = printed
                state.view = shown.view
                Task { await printing.run(InboxPrint(service: env.service, list: .recipients(id), state: state), title: l10n.t("inbox-recipient-status")) }
            },
            header: { header }
        )
        .quickLookPreview($printing.document)
    }

    @ViewBuilder private var header: some View {
        InboxFeedback(actions: pager.actions, fallback: nil)
        if let failure = printing.failure { AbsenceProblemBanner(error: failure) }
        // FR-019: who has not acknowledged or, when that was not asked, who has not opened it.
        if let notice, !notice.item.archived, notice.item.flags.requestAcknowledgement || (shown.counts["unopened"] ?? 1) > 0 {
            InboxButton(
                l10n.t(notice.item.flags.requestAcknowledgement ? "inbox-remind" : "inbox-remind-unopened"),
                enabled: !pager.actions.busy && !reminded
            ) {
                let sequence = notice.item.sequence
                pager.actions.write { [env, id, inviter, l10n, digits] key in
                    let sent = try await env.service.remind(id, sequence: sequence, key: key).targetCount
                    reminded = true
                    inviter?.toast.show(digits.format(l10n.t("inbox-reminder-sent", sent)))
                }
            }
        }
    }

    private func load() async {
        await pager.reload()
        notice = try? await env.service.notice(id)
    }

    private func stateLabel(_ state: InboxSchemas.RecipientStatus.StatePayload) -> String {
        switch state {
        case .notOpened: l10n.t("inbox-not-opened")
        case .opened: l10n.t("inbox-opened")
        case .acknowledged: l10n.t("inbox-acknowledged")
        }
    }
}

// MARK: History, correction, archive

/// Every version of the notice; correcting and archiving are on the notice itself (FR-044).
struct NoticeHistoryView: View {
    let onBack: () -> Void

    @State private var pager: InboxPager<InboxSchemas.Version>
    @WrittenDates private var dates
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, onBack: @escaping () -> Void) {
        self.onBack = onBack
        _pager = State(initialValue: InboxPager(actions: InboxActions(onFailure: env.onFailure), identity: { $0.sequence }) { cursor in
            let page = try await env.service.history(id, cursor: cursor)
            return (page.items, page.nextCursor)
        })
    }

    var body: some View {
        InboxPage(title: l10n.t("inbox-history"), onBack: onBack) {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await pager.reload() } })
                ForEach(pager.items, id: \.sequence) { version in
                    InboxHeading(text: kind(version.kind))
                    InboxText(text: dates.moment(version.at))
                    if let body = version.body { InboxText(text: body) }
                }
                InboxMoreButton(pager: pager)
            }
            .mbLoad(owner: pager) { await pager.reload(); return pager.actions.error == nil }
        }
    }

    private func kind(_ kind: InboxSchemas.Version.KindPayload) -> String {
        switch kind {
        case .published: l10n.t("inbox-published")
        case .minorCorrection: l10n.t("inbox-minor-correction")
        case .significantCorrection: l10n.t("inbox-significant-correction")
        case .archived: l10n.t("inbox-archived")
        }
    }
}

/// The correction starts from the text that was sent.
private struct CorrectionSheet: View {
    let env: InboxEnv
    let detail: InboxSchemas.NoticeDetail
    let onDone: () -> Void

    @State private var actions: InboxActions
    @State private var text: String
    @State private var subject: String
    @State private var reason = ""
    @State private var significant = false
    @State private var freshAcknowledgement = false
    @Environment(\.dismiss) private var dismiss
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, detail: InboxSchemas.NoticeDetail, onDone: @escaping () -> Void) {
        self.env = env
        self.detail = detail
        self.onDone = onDone
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
        _text = State(initialValue: detail.body)
        _subject = State(initialValue: detail.item.title ?? "")
    }

    var body: some View {
        InboxFormSheet(title: l10n.t("inbox-correct")) {
            InboxTitleField(text: $subject, enabled: !actions.busy)
            MbTextArea(label: l10n.t("inbox-body"), text: $text, maxChars: 4000, enabled: !actions.busy)
            MbCheckbox(label: l10n.t("inbox-significant-correction"), isOn: $significant, enabled: !actions.busy)
            if significant && detail.item.flags.requestAcknowledgement {
                MbCheckbox(label: l10n.t("inbox-fresh-ack"), isOn: $freshAcknowledgement, enabled: !actions.busy)
            }
            MbTextArea(label: l10n.t("inbox-change-reason"), text: $reason, maxChars: 500, enabled: !actions.busy)
            InboxFeedback(actions: actions)
        } buttons: {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
            MbButton(l10n.t("inbox-correct-short"), size: .wide, enabled: !blank(text) && !blank(reason) && !actions.busy) {
                let input = InboxSchemas.Correction(
                    title: subject, sequence: detail.item.sequence, kind: significant ? .significantCorrection : .minorCorrection,
                    body: text, reason: reason, freshAcknowledgement: significant && freshAcknowledgement
                )
                actions.write { [env, id = detail.item.id, onDone] key in
                    _ = try await env.service.correct(id, input, key: key)
                    onDone()
                }
            }
        }
    }

    private func blank(_ text: String) -> Bool { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
}

private struct ArchiveSheet: View {
    let env: InboxEnv
    let detail: InboxSchemas.NoticeDetail
    let onDone: () -> Void

    @State private var actions: InboxActions
    @State private var reason = ""
    @Environment(\.dismiss) private var dismiss
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, detail: InboxSchemas.NoticeDetail, onDone: @escaping () -> Void) {
        self.env = env
        self.detail = detail
        self.onDone = onDone
        _actions = State(initialValue: InboxActions(onFailure: env.onFailure))
    }

    var body: some View {
        InboxFormSheet(title: l10n.t("inbox-archive-notice")) {
            InboxCaption(text: detail.item.title ?? detail.item.summary)
            MbTextArea(label: l10n.t("inbox-change-reason"), text: $reason, maxChars: 500, enabled: !actions.busy)
            InboxFeedback(actions: actions)
        } buttons: {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
            MbButton(
                l10n.t("inbox-archive-short"), variant: .danger, size: .wide,
                enabled: !reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !actions.busy
            ) {
                let input = InboxSchemas.Archive(sequence: detail.item.sequence, reason: reason)
                actions.write { [env, id = detail.item.id, onDone] key in
                    _ = try await env.service.archive(id, input, key: key)
                    onDone()
                }
            }
        }
    }
}
