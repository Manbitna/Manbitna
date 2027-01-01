import SwiftUI

/// Compact 3-part segmented week selector (067 FR-009..FR-013; Android `WeekNavigator`, web `.of-week-nav`).
/// Shows `← السابق | هذا الأسبوع | التالي →` (auto-mirrored in RTL to `→ السابق | هذا الأسبوع | التالي ←`).
/// Tints «هذا الأسبوع» with the school's main tint on the current week only, and shows a compact month/year tag off it.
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

    /// Compact month/year tag for a week off the current week; empty on the current week.
    static func monthTag(
        days: [LocalDate], showsCurrent: Bool, language: String, monthNames: String?, digits: SchoolDigits, l10n: L10n
    ) -> String {
        guard showsCurrent, let first = days.first, let last = days.last,
              let firstYM = YearMonth(year: first.year, month: first.month),
              let lastYM = YearMonth(year: last.year, month: last.month)
        else { return "" }
        if first.year == last.year && first.month == last.month {
            return formatMonthYear(firstYM, language: language, monthNames: monthNames, digits: digits)
        }
        let from = first.year == last.year
            ? monthName(first.month, language: language, monthNames: monthNames)
            : formatMonthYear(firstYM, language: language, monthNames: monthNames, digits: digits)
        let to = monthName(last.month, language: language, monthNames: monthNames)
        return l10n.t("wg-month-tag-span", from, to, digits.format(String(last.year)))
    }

    var body: some View {
        let language = l10n.language.rawValue
        let isCurrent = !showsCurrent
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let tag = Self.monthTag(days: days, showsCurrent: showsCurrent, language: language, monthNames: monthNames, digits: digits, l10n: l10n)
        let spokenWeek: String = {
            guard let first = days.first, let last = days.last else { return l10n.t("schedule-week-nav") }
            return l10n.t(
                "schedule-week-label",
                formatShortDate(first, language: language, monthNames: monthNames, digits: digits),
                formatShortDate(last, language: language, monthNames: monthNames, digits: digits)
            )
        }()

        VStack(alignment: .trailing, spacing: Tokens.Space.s2) {
            HStack(spacing: 0) {
                // `arrow-left` is marked `language-direction: left-to-right` in Icons.xcassets, so SwiftUI
                // mirrors it to point right (→) at the start of an RTL row; `arrow-right` mirrors to ← at the end.
                stepButton(
                    icon: "arrow-left",
                    leadingIcon: true,
                    fullLabel: l10n.t("schedule-week-prev-label"),
                    shortLabel: l10n.t("schedule-week-prev-short"),
                    spoken: l10n.t("schedule-week-prev"),
                    action: onPrevious
                )
                divider
                Button(action: onCurrent) {
                    Text(verbatim: l10n.t("schedule-week-this-label"))
                        .mbText(theme.type.small).fontWeight(.semibold)
                        .foregroundStyle(isCurrent ? theme.colors.mainText : theme.colors.fg)
                        .lineLimit(1)
                        .minimumScaleFactor(0.85)
                        .padding(.horizontal, Tokens.Space.s2)
                        .frame(maxWidth: .infinity, minHeight: Tokens.Size.touchTarget)
                        .background(isCurrent ? theme.colors.mainTint : .clear)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(isCurrent)
                .accessibilityLabel(l10n.t("schedule-week-this-label"))
                .accessibilityAddTraits(isCurrent ? [.isButton, .isSelected] : .isButton)
                divider
                stepButton(
                    icon: "arrow-right",
                    leadingIcon: false,
                    fullLabel: l10n.t("schedule-week-next-label"),
                    shortLabel: l10n.t("schedule-week-next-short"),
                    spoken: l10n.t("schedule-week-next"),
                    action: onNext
                )
            }
            .background(theme.colors.surface, in: shape)
            .clipShape(shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
            .accessibilityElement(children: .contain)
            .accessibilityLabel(spokenWeek)
            .accessibilityIdentifier(identifier)

            if !tag.isEmpty {
                Text(verbatim: tag)
                    .mbText(theme.type.caption).fontWeight(.semibold)
                    .foregroundStyle(theme.colors.fg2)
                    .padding(.horizontal, Tokens.Space.s2)
                    .padding(.vertical, Tokens.Space.s1)
                    .background(theme.colors.surface, in: Capsule())
                    .overlay(Capsule().strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
                    .accessibilityIdentifier("\(identifier).monthTag")
            }
        }
    }

    private var divider: some View {
        Rectangle()
            .fill(theme.colors.line)
            .frame(width: Tokens.Size.hair)
            .accessibilityHidden(true)
    }

    private func stepButton(
        icon: String, leadingIcon: Bool, fullLabel: String, shortLabel: String, spoken: String, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            ViewThatFits(in: .horizontal) {
                stepLabel(icon: icon, leadingIcon: leadingIcon, text: fullLabel)
                stepLabel(icon: icon, leadingIcon: leadingIcon, text: shortLabel)
            }
            .padding(.horizontal, Tokens.Space.s2)
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.touchTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(spoken)
    }

    private func stepLabel(icon: String, leadingIcon: Bool, text: String) -> some View {
        HStack(spacing: Tokens.Space.s1) {
            if leadingIcon { MbIconImage(name: icon, size: 16, color: theme.colors.fg).accessibilityHidden(true) }
            Text(verbatim: text)
                .mbText(theme.type.small).fontWeight(.semibold)
                .foregroundStyle(theme.colors.fg)
                .lineLimit(1)
                .fixedSize(horizontal: true, vertical: false)
            if !leadingIcon { MbIconImage(name: icon, size: 16, color: theme.colors.fg).accessibilityHidden(true) }
        }
    }
}
