import SwiftUI

/// A group request from a cancelled session (FR-021, FR-022; Android `GroupTrackingScreen`): «ردود الأولياء
/// n/m», counts by answer, then one line per pupil in the school's order (what needs action first). A row opens
/// that pupil's tracking.
struct GroupTrackingView: View {
    @State var model: PresenceGroupModel
    let open: (SchoolRoute) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        AbsenceScroll {
            if let group = model.group {
                AbsenceHeading(text: group.sessionLabel)
                AbsenceLine(text: digits.format(group.repliesLabel), strong: true)
                MbDetails(rows: [MbDetailRow(label: l10n.t("presence-app-waiting-place"), value: group.waitingPlace)])
                    .padding(.horizontal, Tokens.Space.s4)
                let lines = PresenceCounts.lines(group.counts, l10n: l10n)
                if !lines.isEmpty {
                    AbsenceLine(text: digits.format(lines.joined(separator: " · ")), muted: true)
                        .accessibilityIdentifier("presence.group.counts")
                }
                if let name = group.escalatedTo { AbsenceLine(text: l10n.t("presence-app-escalated-to", name), muted: true) }
                VStack(spacing: 0) {
                    ForEach(Array(group.rows.enumerated()), id: \.element.requestId) { index, row in
                        MbListRow(
                            primary: row.studentName, secondary: PresenceRows.line(row, l10n: l10n, digits: digits),
                            showDivider: index < group.rows.count - 1,
                            onTap: { open(SchoolRoute(.PresenceRequest, id: row.requestId)) }
                        ) { MbChevron() }
                        .accessibilityIdentifier("presence.group.row")
                    }
                }
            } else if let failure = model.failure {
                AbsenceProblemBanner(error: failure) { Task { await model.load() } }
            } else {
                MbSkeleton().padding(.horizontal, Tokens.Space.s4)
            }
        }
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .accessibilityIdentifier("presence.group")
    }
}

enum PresenceRows {
    /// One line (FR-021): the first guardian, the answer or state, the minutes since.
    static func line(_ row: PresenceWire.TrackingRow, l10n: L10n, digits: SchoolDigits) -> String {
        [row.firstGuardian, row.answerLabel ?? row.stateLabel, row.sinceLabel ?? digits.format(l10n.t("presence-app-minutes-ago", String(row.minutesSince)))]
            .compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
    }
}
