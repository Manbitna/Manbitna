import SwiftUI

/// A group request from a cancelled session (FR-021, FR-022; Android `GroupTrackingScreen`): «ردود الأولياء
/// n/m» and the counts by answer, above the pupils as a data view (046 T017). A row opens that pupil's tracking.
struct GroupTrackingView: View {
    /// A pupil's row, as the school sends it.
    struct Item: Decodable, Sendable {
        let requestId: String
        let studentName: String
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
            row: { item, run in
                let id = item.requestId
                // Open and unanswered, and the alert reached someone: the only rows the school reminds.
                let remindable = !item.answered && item.state == "noAnswer"
                return (id, MbDataRow(
                    id: id, title: item.studentName,
                    second: [item.firstGuardian, item.sinceLabel]
                        .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "),
                    chip: MbDataChip(kind: Self.kind(item.state), label: item.answerLabel ?? item.stateLabel),
                    button: remindable ? MbDataAction(label: l10n.t("presence-remind"), icon: "bell") {
                        run { try await source.post("/presence-requests/\(id)/reminders", json: Data("{}".utf8)) }
                    } : nil,
                    menu: [MbDataAction(label: l10n.t("presence-open"), icon: "user") {
                        open(SchoolRoute(.PresenceRequest, id: id))
                    }]
                ))
            }
        )
        .mbLoad(owner: model, refreshable: false) { await model.load(); return model.failure == nil }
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
