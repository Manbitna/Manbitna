import SwiftUI

/// A group request from a cancelled session (FR-021, FR-022; Android `GroupTrackingScreen`): «ردود الأولياء
/// n/m» and the counts by answer, above the pupils as a data view (046 T017). A row opens that pupil's tracking.
struct GroupTrackingView: View {
    /// A pupil's row, as the school sends it.
    struct Item: Decodable, Sendable {
        let requestId: String
        let studentId: String
        let studentName: String
        let urgent: Bool
        /// 038 FR-065: no verified guardian received the request; `state` stays `notReached`.
        let noGuardian: Bool?
        let firstGuardian: String?
        let state: String
        let stateLabel: String
        let answerLabel: String?
        let sinceLabel: String?
        let answered: Bool
    }

    @State var model: PresenceGroupModel
    let source: any QueueSource
    let open: (SchoolRoute) -> Void

    /// The pupil being handed over from the row.
    @State private var handing: PresenceRequestModel?
    @State private var handed = 0

    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        QueueView<Item>(
            source: source, path: "/presence-request-groups/\(model.groupId)/rows",
            views: [
                ("noanswer", l10n.t("presence-view-no-answer")), ("coming", l10n.t("presence-view-coming")),
                ("all", l10n.t("behaviour-filter-all")),
            ],
            filters: [], searchLabel: l10n.t("presence-search"), emptyText: l10n.t("presence-web-empty"),
            printName: l10n.t("presence-ios-group-title"),
            onOpen: { open(SchoolRoute(.PresenceRequest, id: $0.requestId)) },
            header: { _ in AnyView(summary) },
            onRefresh: { await model.load() },
            refresh: handed,
            row: { item, run in
                let id = item.requestId
                var actions = rowActions(item, run)
                let button = actions.isEmpty ? nil : actions.removeFirst()
                if item.noGuardian == true {
                    actions.append(MbDataAction(label: l10n.t("presence-manage-guardians"), icon: "users") {
                        open(Presence.familyTab(studentId: item.studentId))
                    })
                }
                actions.append(MbDataAction(label: l10n.t("presence-open"), icon: "user") { open(SchoolRoute(.PresenceRequest, id: id)) })
                return (id, MbDataRow(
                    id: id, title: item.studentName,
                    second: [item.sinceLabel, item.firstGuardian]
                        .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "),
                    chip: MbDataChip(kind: Self.kind(item.state), label: item.answerLabel ?? item.stateLabel),
                    button: button, menu: actions
                ))
            }
        )
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
        .mbBottomSheet(
            isPresented: Binding(get: { handing != nil }, set: { if !$0 { handing = nil } }), title: l10n.t(PresenceText.handoverTitle)
        ) {
            if let handing, let detail = handing.detail {
                if let failure = handing.failure { MbBanner(kind: .error, text: failure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4) }
                HandoverSheet(detail: detail) { input in
                    Task {
                        guard await handing.handOver(input) else { return }
                        self.handing = nil
                        handed += 1
                        await model.load()
                    }
                }
            }
        }
    }

    /// As the server's web row (FR-065): whoever is on the way is handed over next, the others are called; a reminder
    /// only where someone still has to answer.
    private func rowActions(
        _ item: Item, _ run: @escaping (@escaping @MainActor () async throws -> Void) -> Void
    ) -> [MbDataAction] {
        guard !["handedOver", "cancelled", "closed"].contains(item.state) else { return [] }
        let (id, service) = (item.requestId, model.service)
        let call = model.group?.canCall == true ? MbDataAction(label: l10n.t("presence-app-call"), icon: "phone") {
            open(CallTopic.presenceRoute(studentId: item.studentId, requestId: id))
        } : nil
        let handOver = item.urgent ? MbDataAction(label: l10n.t(PresenceText.handover), icon: "circle-check") {
            run {
                let request = PresenceRequestModel(service: service, requestId: id)
                await request.load()
                if let failure = request.failure { throw failure }
                handing = request
            }
        } : nil
        let remind = !item.answered && item.state == "noAnswer" ? MbDataAction(label: l10n.t("presence-remind"), icon: "bell") {
            run {
                let told = try await service.remind(id)
                inviter?.toast.show(told.text(l10n, digits))
            }
        } : nil
        let onTheWay = ["coming", "someoneElse"].contains(item.state)
        return (onTheWay ? [handOver, call, remind] : [call, handOver, remind]).compactMap { $0 }
    }

    static func kind(_ state: String) -> MbStatusKind {
        switch state {
        case "callMe", "notReached": .absent
        case "noAnswer": .late
        case "coming", "someoneElse", "answered", "handedOver": .present
        default: .neutral
        }
    }

    private var summary: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let group = model.group {
                AbsenceHeading(text: group.sessionLabel)
                AbsenceLine(text: digits.format(group.repliesLabel), strong: true)
                MbDetails(rows: [MbDetailRow(label: l10n.t("presence-app-waiting-place"), value: group.waitingPlace)])
                    .padding(.horizontal, Tokens.Space.s4)
                let lines = PresenceCounts.lines(group.counts, l10n: l10n)
                if !lines.isEmpty { AbsenceLine(text: digits.format(lines.joined(separator: " · ")), muted: true) }
                if let name = group.escalatedTo { AbsenceLine(text: l10n.t("presence-app-escalated-to", name), muted: true) }
            } else if let failure = model.failure {
                AbsenceProblemBanner(error: failure) { Task { await model.load() } }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, Tokens.Space.s4)
        // The data view insets its header; these blocks bring their own inset.
        .padding(.horizontal, -Tokens.Space.s3)
    }
}
