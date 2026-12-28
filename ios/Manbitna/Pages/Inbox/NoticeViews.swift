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

    @State private var model: NoticeModel
    @State private var appeared = false
    @State private var replyChild: String?
    @State private var replyBody = ""
    @State private var replyTitle = ""
    @Environment(\.scenePhase) private var scenePhase
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        env: InboxEnv, id: String, onBack: @escaping () -> Void, onHistory: @escaping () -> Void,
        onStatus: @escaping () -> Void, onThread: @escaping (String) -> Void
    ) {
        self.env = env
        self.id = id
        self.onBack = onBack
        self.onHistory = onHistory
        self.onStatus = onStatus
        self.onThread = onThread
        _model = State(initialValue: NoticeModel(id: id, service: env.service, onFailure: env.onFailure))
    }

    private var showing: Bool { appeared && scenePhase == .active }

    var body: some View {
        InboxPage(title: l10n.t("inbox-notice"), onBack: onBack) {
            if model.load.error?.isNoLongerAvailable == true {
                MbEmptyState(text: l10n.t("inbox-no-longer-available"), icon: "lock")
            } else {
                InboxFeedback(actions: model.load, fallback: { Task { await model.reload() } })
            }
            if let detail = model.detail {
                if detail.canAcknowledge {
                    MbNotice(notice: data(detail), onAcknowledge: { acknowledge() })
                } else {
                    MbNotice(notice: data(detail))
                }
                InboxFeedback(actions: model.actions)
                reply(detail)
                InboxButton(l10n.t("inbox-history"), enabled: !model.actions.busy, action: onHistory)
                if detail.canViewStatus == true {
                    InboxButton(l10n.t("inbox-recipient-status"), enabled: !model.actions.busy, action: onStatus)
                }
            }
        }
        .mbLoad(owner: model) { await model.reload(); return model.load.error == nil }
        .onAppear { appeared = true }
        .onDisappear { appeared = false }
        .task(id: showing) { await model.setDisplayed(showing) }
    }

    private func acknowledge() {
        guard !model.actions.busy else { return }
        Task { await model.acknowledge() }
    }

    private func data(_ detail: InboxSchemas.NoticeDetail) -> MbNoticeData {
        let item = detail.item
        let clock = InboxClock(zone: env.timezone, language: l10n.language, digits: digits)
        return MbNoticeData(
            id: item.id, sender: item.attribution.label, title: item.title ?? item.summary, time: clock.string(item.publishedAt),
            body: detail.body == item.summary ? "" : detail.body, chips: item.classLabels + item.badges(l10n),
            unread: false, important: item.flags.important, pinned: item.pinned == true,
            correctionNote: nil, requiresAck: detail.canAcknowledge,
            acknowledgedAt: item.state == .acknowledged ? l10n.t("inbox-acknowledged") : nil
        )
    }

    @ViewBuilder private func reply(_ detail: InboxSchemas.NoticeDetail) -> some View {
        if !detail.replyChildren.isEmpty || detail.canReplyToOfficeWithoutChild {
            let only = detail.replyChildren.count == 1 ? detail.replyChildren.first?.id : nil
            let chosen = replyChild ?? only
            InboxHeading(text: l10n.t("inbox-private-reply"))
            if !detail.replyChildren.isEmpty {
                MbRadioGroup(
                    legend: l10n.t("android-enquiry-about"),
                    options: detail.replyChildren.map { MbOption(id: $0.id, label: $0.label) },
                    selectedId: chosen, enabled: !model.actions.busy
                ) { replyChild = $0 }
            }
            InboxTitleField(text: $replyTitle, enabled: !model.actions.busy)
            MbTextArea(label: l10n.t("inbox-post"), text: $replyBody, maxChars: 4000, enabled: !model.actions.busy)
            InboxButton(
                l10n.t("inbox-send"),
                enabled: !model.actions.busy && !replyBody.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    && (chosen != nil || detail.canReplyToOfficeWithoutChild)
            ) {
                let input = InboxSchemas.ThreadInput(title: replyTitle.isEmpty ? nil : replyTitle, kind: .noticeReply, noticeId: id, childId: chosen, body: replyBody)
                model.actions.write { [env, onThread] key in
                    onThread(try await env.service.startThread(input, key: key).id)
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
    @Environment(\.l10n) private var l10n

    init(env: InboxEnv, id: String, onBack: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.onBack = onBack
        let actions = InboxActions(onFailure: env.onFailure)
        let shown = RecipientViews()
        _shown = State(initialValue: shown)
        _pager = State(initialValue: InboxPager(actions: actions, identity: { $0.id }) { cursor in
            let page = try await env.service.recipients(id, cursor: cursor, view: shown.view)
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
    }

    private var list: some View {
        MbDataView(
            state: $listState,
            rows: pager.items.map { MbDataRow(id: $0.id, title: $0.label, second: stateLabel($0.state)) },
            total: shown.total ?? pager.items.count, emptyText: l10n.t("inbox-no-recipients"),
            views: [
                MbViewTab(key: "unopened", label: l10n.t("inbox-not-opened"), count: shown.counts["unopened"] ?? 0),
                MbViewTab(key: "opened", label: l10n.t("inbox-opened"), count: shown.counts["opened"] ?? 0),
                MbViewTab(key: "all", label: l10n.t("dv-all"), count: shown.counts["all"] ?? 0),
            ],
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
        if let notice, !notice.item.archived, notice.item.flags.requestAcknowledgement {
            if reminded { InboxText(text: l10n.t("inbox-reminded")) }
            InboxButton(l10n.t("inbox-remind"), enabled: !pager.actions.busy && !reminded) {
                let sequence = notice.item.sequence
                pager.actions.write { [env, id] key in
                    _ = try await env.service.remind(id, sequence: sequence, key: key)
                    reminded = true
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

struct NoticeHistoryView: View {
    let env: InboxEnv
    let id: String
    let onBack: () -> Void

    @State private var generation = 0

    @Environment(\.l10n) private var l10n

    var body: some View {
        InboxPage(title: l10n.t("inbox-history"), onBack: onBack) {
            HistoryContent(env: env, id: id) { generation += 1 }
                .id(generation)
        }
    }
}

private struct HistoryContent: View {
    let env: InboxEnv
    let id: String
    let changed: () -> Void

    @State private var pager: InboxPager<InboxSchemas.Version>
    @State private var detail: InboxSchemas.NoticeDetail?
    @State private var archiveReason = ""
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(env: InboxEnv, id: String, changed: @escaping () -> Void) {
        self.env = env
        self.id = id
        self.changed = changed
        let actions = InboxActions(onFailure: env.onFailure)
        _pager = State(initialValue: InboxPager(actions: actions, identity: { $0.sequence }) { cursor in
            let page = try await env.service.history(id, cursor: cursor)
            return (page.items, page.nextCursor)
        })
    }

    var body: some View {
        let clock = InboxClock(zone: env.timezone, language: l10n.language, digits: digits)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            InboxFeedback(actions: pager.actions, fallback: pager.loaded ? nil : { Task { await load() } })
            if pager.loaded {
                ForEach(pager.items, id: \.sequence) { version in
                    InboxHeading(text: kind(version.kind))
                    InboxText(text: clock.string(version.at))
                    if let body = version.body { InboxText(text: body) }
                }
                InboxMoreButton(pager: pager)
                if let detail {
                    CorrectionForm(detail: detail, actions: pager.actions) { correction, key in
                        _ = try await env.service.correct(id, correction, key: key)
                        changed()
                    }
                    if detail.canArchive == true {
                        InboxHeading(text: l10n.t("inbox-archive-notice"))
                        MbTextArea(
                            label: l10n.t("inbox-change-reason"), text: $archiveReason, maxChars: 500,
                            enabled: !pager.actions.busy
                        )
                        InboxButton(
                            l10n.t("inbox-archive-notice"),
                            enabled: !archiveReason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !pager.actions.busy
                        ) {
                            let input = InboxSchemas.Archive(sequence: detail.item.sequence, reason: archiveReason)
                            pager.actions.write { [env, id] key in
                                _ = try await env.service.archive(id, input, key: key)
                                changed()
                            }
                        }
                    }
                }
            }
        }
        .mbLoad(owner: pager) { await load(); return pager.actions.error == nil }
    }

    private func load() async {
        await pager.reload()
        detail = try? await env.service.notice(id)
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

private struct CorrectionForm: View {
    let detail: InboxSchemas.NoticeDetail
    let actions: InboxActions
    let correct: @MainActor (InboxSchemas.Correction, String) async throws -> Void

    @State private var text: String
    @State private var reason = ""
    @State private var subject = ""
    @State private var significant = false
    @State private var freshAcknowledgement = false
    @Environment(\.l10n) private var l10n

    init(
        detail: InboxSchemas.NoticeDetail, actions: InboxActions,
        correct: @escaping @MainActor (InboxSchemas.Correction, String) async throws -> Void
    ) {
        self.detail = detail
        self.actions = actions
        self.correct = correct
        _text = State(initialValue: detail.body)
        _subject = State(initialValue: detail.item.title ?? "")
    }

    var body: some View {
        if detail.canCorrect == true {
            InboxHeading(text: l10n.t("inbox-correct"))
            InboxTitleField(text: $subject, enabled: !actions.busy)
            MbTextArea(label: l10n.t("inbox-body"), text: $text, maxChars: 4000, enabled: !actions.busy)
            MbCheckbox(label: l10n.t("inbox-significant-correction"), isOn: $significant, enabled: !actions.busy)
            if significant && detail.item.flags.requestAcknowledgement {
                MbCheckbox(label: l10n.t("inbox-fresh-ack"), isOn: $freshAcknowledgement, enabled: !actions.busy)
            }
            MbTextArea(label: l10n.t("inbox-change-reason"), text: $reason, maxChars: 500, enabled: !actions.busy)
            InboxButton(
                l10n.t("inbox-correct"),
                enabled: !blank(text) && !blank(reason) && !actions.busy
            ) {
                let input = InboxSchemas.Correction(
                    title: subject, sequence: detail.item.sequence, kind: significant ? .significantCorrection : .minorCorrection,
                    body: text, reason: reason, freshAcknowledgement: significant && freshAcknowledgement
                )
                actions.write { [correct] key in try await correct(input, key) }
            }
        }
    }

    private func blank(_ text: String) -> Bool { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
}
