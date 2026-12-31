import SwiftUI

/// Draws green corner-found markers where the paper lies (no alignment frame, FR-006).
struct CornerDotsOverlay: View {
    let cornersNormalized: [Point2D]
    @Environment(\.mbTheme) private var theme

    var body: some View {
        GeometryReader { proxy in
            ForEach(Array(cornersNormalized.enumerated()), id: \.offset) { _, pt in
                Circle()
                    .fill(theme.colors.present)
                    .frame(width: 14, height: 14)
                    .position(x: pt.x * proxy.size.width, y: pt.y * proxy.size.height)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Shows which pages of a multi-page sheet are read and which is next (FR-009, p_pages).
struct MultiPageStrip: View {
    let totalPages: Int
    let readPages: Set<Int>
    let pageSize: Int
    let duplicatePage: Int?
    let onManualPage: (Int) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let nextPage = (1...max(1, totalPages)).first { !readPages.contains($0) } ?? totalPages
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            if let duplicatePage {
                Text(verbatim: l10n.t("paper-photo-page-duplicate", digits.format(String(duplicatePage)), digits.format(String(nextPage))))
                    .mbText(theme.type.small).foregroundStyle(theme.colors.late)
            }
            HStack(spacing: Tokens.Space.s2) {
                ForEach(1...max(1, totalPages), id: \.self) { p in
                    let done = readPages.contains(p)
                    let from = (p - 1) * pageSize + 1
                    let to = p * pageSize
                    MbListCard {
                        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                            HStack(spacing: Tokens.Space.s1) {
                                MbIconImage(name: done ? "circle-check" : "camera", size: 16, color: done ? theme.colors.present : theme.colors.mainText)
                                Text(verbatim: l10n.t("paper-photo-page-title", digits.format(String(p))))
                                    .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            }
                            Text(verbatim: l10n.t("paper-photo-page-range", digits.format(String(from)), digits.format(String(to))))
                                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                        .padding(Tokens.Space.s3)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            if !readPages.contains(nextPage) {
                MbButton(l10n.t("paper-photo-page-manual", digits.format(String(nextPage))), variant: .secondary, icon: "pencil", size: .wide) {
                    onManualPage(nextPage)
                }
            }
        }
    }
}

/// Result overlay over the camera once a sheet is read (p_done, US2 scenario 2).
struct ReadingDoneOverlay: View {
    let sheetName: String
    let subtitle: String
    let absent: Int
    let late: Int
    let excused: Int
    let present: Int
    let toConfirm: Int
    let onAnother: () -> Void
    let onReview: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                    Text(verbatim: sheetName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: subtitle).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                }
                HStack(spacing: Tokens.Space.s2) {
                    if absent > 0 { MbStatusChip(kind: .absent, label: digits.format(l10n.t("paper-photo-count-absent", absent))) }
                    if late > 0 { MbStatusChip(kind: .late, label: digits.format(l10n.t("paper-photo-count-late", late))) }
                    if excused > 0 { MbStatusChip(kind: .neutral, label: digits.format(l10n.t("paper-photo-count-excused", excused))) }
                    MbStatusChip(kind: .present, label: digits.format(l10n.t("paper-photo-count-present", present)))
                    if toConfirm > 0 { MbStatusChip(kind: .late, label: digits.format(l10n.t("paper-photo-count-confirm", toConfirm))) }
                }
                HStack(spacing: Tokens.Space.s2) {
                    MbButton(l10n.t("paper-photo-another-sheet"), variant: .secondary, size: .wide, action: onAnother)
                    MbButton(l10n.t("paper-photo-review"), icon: "clipboard-check", size: .wide, action: onReview)
                }
            }
            .padding(Tokens.Space.s4)
        }
    }
}

/// One stop message and one clear way on (FR-018: p_doubt, p_replaced, p_layout, p_slip, p_nocam).
enum ReadingStopKind {
    case mostlyDoubtful(clear: Int, total: Int, onRetry: () -> Void, onManual: () -> Void)
    case replaced(newNumber: Int, date: String, onOpenReplacement: () -> Void, onClose: () -> Void)
    case newerLayout(onUpdate: () -> Void, onManual: () -> Void)
    case handwrittenForm(isSlip: Bool, teacher: String, onOpenForm: () -> Void, onClose: () -> Void)
    case cameraDenied(onOpenSettings: () -> Void, onPaperSheets: () -> Void)
}

struct ReadingStopCard: View {
    let stop: ReadingStopKind
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        MbListCard {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                switch stop {
                case .mostlyDoubtful(let clear, let total, let onRetry, let onManual):
                    MbIconImage(name: "circle-help", size: 24, color: theme.colors.late)
                    Text(verbatim: l10n.t("paper-photo-mostly-doubtful-title")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: l10n.t("paper-photo-mostly-doubtful-body")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    GeometryReader { proxy in
                        let ratio = total == 0 ? 0.0 : min(1.0, max(0.0, Double(clear) / Double(total)))
                        ZStack(alignment: .leading) {
                            RoundedRectangle(cornerRadius: 4).fill(theme.colors.bg)
                            RoundedRectangle(cornerRadius: 4).fill(theme.colors.main).frame(width: proxy.size.width * ratio)
                        }
                    }
                    .frame(height: 8)
                    Text(verbatim: l10n.t("paper-photo-clear-of-total", digits.format(String(clear)), digits.format(String(total))))
                        .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-photo-manual-entry"), variant: .secondary, size: .wide, action: onManual)
                        MbButton(l10n.t("paper-photo-rescan"), icon: "camera", size: .wide, action: onRetry)
                    }
                case .replaced(let newNumber, let date, let onOpen, let onClose):
                    MbIconImage(name: "refresh-cw", size: 24, color: theme.colors.late)
                    Text(verbatim: l10n.t("paper-photo-replaced-title")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: l10n.t("paper-photo-replaced-body", digits.format(String(newNumber)), date))
                        .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("action-close"), variant: .secondary, size: .wide, action: onClose)
                        MbButton(l10n.t("paper-photo-open-sheet", digits.format(String(newNumber))), size: .wide, action: onOpen)
                    }
                case .newerLayout(let onUpdate, let onManual):
                    MbIconImage(name: "download", size: 24, color: theme.colors.late)
                    Text(verbatim: l10n.t("paper-photo-layout-new-title")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: l10n.t("paper-photo-layout-new-body")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-photo-update-app"), variant: .secondary, size: .wide, action: onUpdate)
                        MbButton(l10n.t("paper-photo-manual-entry"), icon: "pencil", size: .wide, action: onManual)
                    }
                case .handwrittenForm(let isSlip, let teacher, let onOpen, let onClose):
                    MbIconImage(name: "pencil", size: 24, color: theme.colors.mainText)
                    Text(verbatim: l10n.t(isSlip ? "paper-photo-slip-title" : "paper-photo-request-title"))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: l10n.t(isSlip ? "paper-photo-slip-body" : "paper-photo-request-body", teacher))
                        .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("action-close"), variant: .secondary, size: .wide, action: onClose)
                        MbButton(l10n.t("paper-photo-open-form"), icon: "pencil", size: .wide, action: onOpen)
                    }
                case .cameraDenied(let onSettings, let onSheets):
                    MbIconImage(name: "camera", size: 24, color: theme.colors.late)
                    Text(verbatim: l10n.t("paper-photo-nocam-title")).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    Text(verbatim: l10n.t("paper-photo-nocam-ios")).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                    HStack(spacing: Tokens.Space.s2) {
                        MbButton(l10n.t("paper-title"), variant: .secondary, size: .wide, action: onSheets)
                        MbButton(l10n.t("paper-photo-open-settings"), icon: "settings", size: .wide, action: onSettings)
                    }
                }
            }
            .padding(Tokens.Space.s4)
        }
    }
}
