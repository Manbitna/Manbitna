import SwiftUI

/// One pill: previous, the week's dates, next; the dates lead back to this week when another shows (048 FR-022).
struct MbWeekNavigator: View {
    let days: [LocalDate]
    let monthNames: String?
    let showsCurrent: Bool
    let identifier: String
    let onPrevious: () -> Void
    let onCurrent: () -> Void
    let onNext: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let language = l10n.language.rawValue
        let label = l10n.t(
            "schedule-week-label",
            formatShortDate(days[0], language: language, monthNames: monthNames, digits: digits),
            formatShortDate(days[days.count - 1], language: language, monthNames: monthNames, digits: digits)
        )
        HStack(spacing: 0) {
            MbIconButton(icon: "chevron-left", label: l10n.t("schedule-week-prev"), action: onPrevious)
            Button(action: onCurrent) {
                VStack(spacing: 0) {
                    Text(verbatim: label).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                    if showsCurrent { Text(verbatim: l10n.t("schedule-week-back")).mbText(theme.type.small).foregroundStyle(theme.colors.mainText) }
                }
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity, minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!showsCurrent)
            MbIconButton(icon: "chevron-right", label: l10n.t("schedule-week-next"), action: onNext)
        }
        .padding(.horizontal, Tokens.Space.s1)
        .background(theme.colors.raised, in: Capsule())
        .overlay(Capsule().stroke(theme.colors.line))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
        .accessibilityIdentifier(identifier)
    }
}
