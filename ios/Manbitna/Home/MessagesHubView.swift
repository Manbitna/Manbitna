import SwiftUI

/// الرسائل (033 US4; Android `MessagesSegmentRow`): the segment row above the Conversations and Suggestions
/// pages of each role, the existing screens unchanged below it. One segment left: no row (FR-015).
struct MessagesHubView<Content: View>: View {
    let access: SchoolAccess
    let summary: MessagesSummary
    let current: SchoolPage
    let onSelect: (SchoolPage) -> Void
    @ViewBuilder var content: () -> Content

    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            let segments = MessagesSegments.segments(access, summary: summary)
            if segments.count > 1 {
                MbTabs(tabs: segments.map(tab), selectedId: current.rawValue) { id in
                    if let page = SchoolPage(rawValue: id), page != current { onSelect(page) }
                }
                .accessibilityIdentifier("messages.segments")
            }
            content().frame(maxHeight: .infinity)
        }
    }

    private func tab(_ page: SchoolPage) -> MbTabItem {
        switch page {
        case .Conversations:
            MbTabItem(id: page.rawValue, label: l10n.t("conversations-title"), badgeCount: summary.roomUnread > 0 ? summary.roomUnread : nil)
        case .Suggestions: MbTabItem(id: page.rawValue, label: l10n.t("suggestions-title"))
        default: MbTabItem(id: page.rawValue, label: l10n.t("messages-announcements"), badgeCount: summary.inboxUnread.flatMap { $0 > 0 ? $0 : nil })
        }
    }
}
