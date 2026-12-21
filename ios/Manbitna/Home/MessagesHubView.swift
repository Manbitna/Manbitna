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
    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(spacing: 0) {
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
            } else {
                // One segment left: the bar is hidden on hub pages, so the page names itself (Android `MessagesSegmentRow`).
                MbTopBar(title: l10n.t("nav-messages")) { EmptyView() }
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

/// The row under the Messages segments, shared by the three of them as on التواصل (028 FR-033): filter chips that
/// scroll when they do not fit, then the settings button and the create button, each only when the person may use it.
struct MessagesFilterBar<Settings: View>: View {
    let chips: [MbOption]
    /// The chip that shows as chosen; a chip that opens a page instead of filtering is never chosen.
    let selectedId: String?
    let onSelect: (String) -> Void
    var createLabel: String?
    var onCreate: (() -> Void)?
    @ViewBuilder var settings: () -> Settings

    @Environment(\.mbTheme) private var theme

    var body: some View {
        HStack(spacing: Tokens.Space.s2) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Tokens.Space.s2) { ForEach(chips) { chip in chipButton(chip) } }
            }
            settings()
            if let onCreate, let createLabel {
                Button(action: onCreate) {
                    MbIconImage(name: "plus", size: 18, color: theme.colors.onMain)
                        .frame(width: 34, height: 34)
                        .background(theme.colors.main, in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(createLabel)
                .accessibilityIdentifier("messages.create")
            }
        }
        .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s3)
        .accessibilityIdentifier("messages.filters")
    }

    private func chipButton(_ chip: MbOption) -> some View {
        let active = chip.id == selectedId
        return Button { onSelect(chip.id) } label: {
            Text(verbatim: chip.label)
                .mbText(active ? theme.type.bodyStrong : theme.type.small)
                .foregroundStyle(active ? theme.colors.mainText : theme.colors.fg2)
                .padding(.horizontal, Tokens.Space.s3)
                .frame(height: 34)
                .background(active ? theme.colors.mainTint : theme.colors.surface, in: Capsule())
                .overlay(Capsule().strokeBorder(active ? theme.colors.main.opacity(0.28) : theme.colors.line, lineWidth: Tokens.Size.hair))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? [.isButton, .isSelected] : .isButton)
    }
}

/// The round settings glyph of the filter row: a Button label or a Menu label.
struct MessagesSettingsIcon: View {
    @Environment(\.mbTheme) private var theme

    var body: some View {
        MbIconImage(name: "settings", size: 18, color: theme.colors.fg2)
            .frame(width: 34, height: 34)
            .background(theme.colors.surface, in: Circle())
    }
}
