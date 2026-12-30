import SwiftUI

/// الرسائل (033 US4; Android `MessagesSegmentRow`): each of its pages draws one title (`MessagesBar`) with the segment
/// row of the role under it. One segment left: no row (FR-015).
struct MessagesHubView<Content: View>: View {
    let access: SchoolAccess
    let summary: MessagesSummary
    let current: SchoolPage
    let onSelect: (SchoolPage) -> Void
    @ViewBuilder var content: () -> Content

    var body: some View {
        content().frame(maxHeight: .infinity)
            .environment(\.messagesSegments, AnyView(MessagesSegmentRow(access: access, summary: summary, current: current, onSelect: onSelect)))
    }
}

extension EnvironmentValues {
    /// The segment row of the Messages page being shown; nil outside الرسائل.
    @Entry var messagesSegments: AnyView?
}

/// The title of a Messages page, «+» and its settings at the end, then the segments. The folders of a page are a menu on
/// the title (DESIGN.md "One row of tabs").
struct MessagesBar<Actions: View>: View {
    var folder: String?
    var onFolder: (() -> Void)?
    @ViewBuilder var actions: () -> Actions

    @Environment(\.messagesSegments) private var segments
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(spacing: 0) {
            MbTopBar(title: l10n.t("nav-messages"), subtitle: folder, onSubtitle: onFolder, actions: actions)
            segments
        }
    }
}

private struct MessagesSegmentRow: View {
    let access: SchoolAccess
    let summary: MessagesSummary
    let current: SchoolPage
    let onSelect: (SchoolPage) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let segments = MessagesSegments.segments(access, summary: summary)
        if segments.count > 1 {
            HStack(spacing: 0) {
                ForEach(segments.map(tab)) { item in
                    let active = item.id == current.rawValue
                    Button {
                        if let page = SchoolPage(rawValue: item.id), page != current { onSelect(page) }
                    } label: {
                        HStack(spacing: 4) {
                            Text(verbatim: item.label).mbText(active ? theme.type.bodyStrong : theme.type.body)
                                .multilineTextAlignment(.center).lineLimit(2)
                                .foregroundStyle(active ? theme.colors.mainText : theme.colors.fg2)
                            if let count = item.badgeCount, count > 0 { MbBadge(count: count) }
                        }
                        .frame(maxWidth: .infinity, minHeight: 48)
                        .background(active ? theme.colors.mainTint : theme.colors.surface, in: RoundedRectangle(cornerRadius: 11))
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(active ? [.isButton, .isSelected] : .isButton)
                }
            }
            .padding(4).background(theme.colors.surface, in: RoundedRectangle(cornerRadius: 14))
            .padding(.horizontal, 12).padding(.vertical, 8)
            .accessibilityIdentifier("messages.segments")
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
