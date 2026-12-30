import Observation
import SwiftUI

/// Where a guardian finds a presence request (FR-018, FR-019; 005 FR-033; Android `GuardianCards`): a Home card
/// while it is open, with «ينتظر ردّك» or the answer given, and the child's page list «طلبات المدرسة» with each
/// request's outcome. Never الرسائل. The foundation's child-item list gives the items; each card reads its
/// request for the state.
@Observable @MainActor
final class PresenceItemStates {
    private(set) var details: [String: PresenceWire.PresenceRequestDetail] = [:]
    let service: any PresenceService

    init(service: any PresenceService) {
        self.service = service
    }

    /// Reads each listed request; one that cannot be read keeps its generic line.
    func load(_ items: [ChildItem]) async {
        for item in items where item.itemType == Presence.itemType {
            if let detail = try? await service.detail(item.noticeId), !Task.isCancelled { details[item.noticeId] = detail }
        }
    }

    /// The state line of a card: the answer given, or the gendered «ينتظر ردّك» while none.
    func status(_ item: ChildItem, l10n: L10n) -> String? {
        guard let detail = details[item.noticeId] else { return nil }
        if !detail.isOpen { return detail.stateLabel }
        return detail.myAnswer.map { l10n.t("presence-app-your-answer", $0.label) } ?? detail.labels?.waiting
    }

    /// FR-019, the child's page: how the request ended or stands. Who collected the child and when, cancelled,
    /// the chosen time or own answer, else the state.
    func outcome(_ item: ChildItem, l10n: L10n, zone: String?, digits: SchoolDigits) -> String? {
        guard let d = details[item.noticeId] else { return nil }
        if let collector = d.handover?.collector {
            let time = d.handover?.at.map { Presence.clock($0, zone: zone, digits: digits) } ?? ""
            return l10n.t("presence-app-collected", collector, time)
        }
        if d.state == .cancelled { return d.stateLabel }
        if let answer = d.myAnswer { return l10n.t("presence-app-your-answer", answer.label) }
        return d.isOpen ? d.labels?.waiting ?? d.stateLabel : d.stateLabel
    }
}

/// The open presence requests on a guardian's Home, urgent first (the school's order), above the child's day.
struct PresenceHomeCards: View {
    let items: [ChildItem]
    let states: PresenceItemStates
    let childName: (String) -> String?
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        ForEach(items) { item in
            let answered = states.details[item.noticeId]?.myAnswer != nil
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: item.urgent ? "triangle-alert" : "calendar", size: 18, color: item.urgent ? theme.colors.absent : theme.colors.mainText)
                    let line = ChildItemWords.line(item, childName: childName(item.studentId), date: nil, l10n: l10n)
                    if !line.isEmpty { Text(verbatim: line).mbText(theme.type.small).foregroundStyle(theme.colors.fg2).mbLineLimit(1) }
                }
                Text(verbatim: item.title).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg).mbLineLimit(1)
                if let status = states.status(item, l10n: l10n) {
                    Text(verbatim: status).mbText(theme.type.small).foregroundStyle(theme.colors.fg2).mbLineLimit(1)
                        .accessibilityIdentifier("presence.card.status")
                }
                HStack {
                    Spacer(minLength: 0)
                    MbButton(l10n.t(answered ? "presence-ios-change-answer" : "child-items-open"), variant: .tinted) {
                        open(SchoolRoute(.PresenceRequest, id: item.noticeId))
                    }
                }
                .padding(.top, 10)
            }
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            // FR-018: the danger tint, as on the web, inside the card's own corners.
            .background(item.urgent ? theme.colors.absent.opacity(0.08) : .clear, in: RoundedRectangle(cornerRadius: theme.radius.card))
            .mbCard()
            .padding(.horizontal, Tokens.Space.s4)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("presence.home-card")
        }
    }
}

/// «طلبات المدرسة» on the child's page: current requests then past ones, each with its state or outcome
/// (who collected the child, the chosen time, cancelled). Hidden when the child has none.
struct PresenceChildSection: View {
    let items: [ChildItem]
    let states: PresenceItemStates
    var zone: String?
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        if !items.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                MbSectionHeader(text: l10n.t("presence-app-child-title"))
                ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
                    MbListRow(
                        primary: item.title,
                        secondary: [item.urgent ? l10n.t("child-items-urgent") : nil, states.outcome(item, l10n: l10n, zone: zone, digits: digits)]
                            .compactMap { $0 }.joined(separator: " · "),
                        showDivider: index < items.count - 1,
                        onTap: { open(SchoolRoute(.PresenceRequest, id: item.noticeId)) },
                        trailing: { MbChevron() }
                    )
                    .accessibilityIdentifier("presence.child-row")
                }
            }
            .accessibilityIdentifier("presence.child-section")
        }
    }
}

extension ChildItem {
    var isPresence: Bool { itemType == Presence.itemType }
}
