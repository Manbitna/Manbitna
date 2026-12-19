import SwiftUI

/// Previous and next week at the two ends, "this week" quiet between them when another week shows. The day
/// switcher below carries the dates, so the week's range is not printed; screen readers hear it on the navigator.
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

    var body: some View {
        let language = l10n.language.rawValue
        let label = l10n.t(
            "schedule-week-label",
            formatShortDate(days[0], language: language, monthNames: monthNames, digits: digits),
            formatShortDate(days[days.count - 1], language: language, monthNames: monthNames, digits: digits)
        )
        HStack(spacing: Tokens.Space.s2) {
            MbButton(l10n.t("schedule-week-prev"), variant: .secondary, action: onPrevious)
            Spacer(minLength: 0)
            if showsCurrent { MbButton(l10n.t("wg-current-week"), variant: .quiet, action: onCurrent) }
            Spacer(minLength: 0)
            MbButton(l10n.t("schedule-week-next"), variant: .secondary, action: onNext)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
        .accessibilityIdentifier(identifier)
    }
}
