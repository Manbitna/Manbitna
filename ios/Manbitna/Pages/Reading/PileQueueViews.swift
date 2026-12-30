import SwiftUI

/// Status chip shared by the check-in pile rows and the confirmation queue (p_pile, p_queue, FR-020).
/// Parity counterpart to Android `PileQueueScreens.kt`.
struct QueuedSheetChip: View {
    let item: QueuedSheetReading
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        switch item.state {
        case .saved:
            MbStatusChip(kind: .present, label: l10n.t("paper-state-entered"), icon: "check")
        case .ready:
            MbStatusChip(kind: .present, label: l10n.t("paper-photo-queue-ready"), icon: "check")
        case .needsConfirm:
            MbStatusChip(kind: .late, label: digits.format(l10n.t("paper-photo-queue-confirm", item.pendingCount)), icon: "circle-help")
        case .needsTyping:
            MbStatusChip(kind: .late, label: digits.format(l10n.t("paper-photo-queue-handwriting", item.handwritingCount)), icon: "pencil")
        case .failed:
            MbStatusChip(kind: .absent, label: l10n.t("paper-error-register"), icon: "triangle-alert")
        }
    }
}

/// Confirmation queue for sheets read during check-in (p_queue, US5.2, FR-020).
struct PileQueueView: View {
    let items: [QueuedSheetReading]
    let onSelect: (QueuedSheetReading) -> Void
    let onStart: () -> Void
    let onDone: () -> Void
    let onBack: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    private var hasPending: Bool {
        items.contains { $0.reading != nil && $0.state != .saved }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbListCard {
                    ForEach(items) { item in
                        let openable = item.reading != nil && item.state != .saved
                        MbListRow(
                            primary: item.sheet.name,
                            secondary: item.sheet.teacher,
                            showDivider: item.id != items.last?.id,
                            onTap: openable ? { onSelect(item) } : nil,
                            dataRow: true,
                            leading: { EmptyView() },
                            trailing: { QueuedSheetChip(item: item) }
                        )
                    }
                }
                HStack(spacing: Tokens.Space.s2) {
                    MbIconImage(name: "info", size: 16, color: theme.colors.fg2)
                    Text(verbatim: l10n.t("paper-photo-queue-privacy"))
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            PaperFoot {
                if hasPending {
                    MbButton(l10n.t("paper-photo-queue-start"), size: .wide, action: onStart)
                } else {
                    MbButton(l10n.t("paper-done"), size: .wide, action: onDone)
                }
            }
        }
        .navigationTitle(l10n.t("paper-photo-queue-title"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onBack) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
            }
        }
    }
}

/// Confirmation summary shown after saving one sheet from the pile queue (p_sent, US5.3).
struct PileSentView: View {
    let savedSheet: PaperSheetRow
    let nextItem: QueuedSheetReading?
    let onNext: () -> Void
    let onDone: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                MbBanner(kind: .success, text: l10n.t("paper-day-sent"))
                MbListCard {
                    VStack(spacing: Tokens.Space.s3) {
                        factRow(l10n.t("records-teacher"), savedSheet.teacher)
                        factRow(l10n.t("paper-source-label"), sheetName(savedSheet.number, l10n, digits))
                        factRow(l10n.t("paper-photo-method-label"), l10n.t("paper-photo-method-read"))
                    }
                    .padding(Tokens.Space.s4)
                }
                if let nextItem {
                    MbListCard {
                        VStack(alignment: .leading, spacing: 0) {
                            Text(verbatim: l10n.t("paper-photo-sent-next"))
                                .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                                .padding(.horizontal, Tokens.Space.s4)
                                .padding(.vertical, Tokens.Space.s3)
                            MbListRow(
                                primary: nextItem.sheet.name,
                                secondary: nextItem.sheet.teacher,
                                showDivider: false,
                                onTap: onNext,
                                dataRow: true,
                                leading: { EmptyView() },
                                trailing: { QueuedSheetChip(item: nextItem) }
                            )
                        }
                    }
                }
            }
            .padding(Tokens.Space.s3)
        }
        .background(theme.colors.bg)
        .safeAreaInset(edge: .bottom) {
            PaperFoot {
                if nextItem != nil {
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-done"), variant: .secondary, size: .wide, action: onDone)
                        MbButton(l10n.t("paper-photo-next-sheet"), size: .wide, action: onNext)
                    }
                } else {
                    MbButton(l10n.t("paper-done"), size: .wide, action: onDone)
                }
            }
        }
        .navigationTitle(savedSheet.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                Button(action: onDone) { Label(l10n.t("action-back"), systemImage: "chevron.backward") }
            }
        }
    }

    private func factRow(_ label: String, _ value: String) -> some View {
        HStack {
            Text(verbatim: label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Spacer()
            Text(verbatim: value).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
        }
    }
}
