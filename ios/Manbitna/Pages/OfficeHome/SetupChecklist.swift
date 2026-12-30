import SwiftUI

/// «إعداد المدرسة» (008 FR-011): the steps of a new school, in order. A step still to do opens the screen that
/// completes it when the viewer may use it; the count leaves the optional steps out.
struct SetupChecklist: View {
    let steps: [HomeWire.SetupStep]
    let go: (HomeWire.Target) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    static func progress(_ steps: [HomeWire.SetupStep]) -> (done: Int, total: Int) {
        let required = steps.filter { !$0.optional }
        return (required.count(where: \.done), required.count)
    }

    var body: some View {
        let progress = Self.progress(steps)
        MbSectionHeader(
            text: l10n.t("setup-title"), count: l10n.t("setup-progress", digits.format(progress.done), digits.format(progress.total))
        )
        .padding(.horizontal, -Tokens.Space.s4)
        MbListCard {
            ForEach(steps, id: \.id) { step in
                let target = step.done ? nil : step.target
                MbListRow(
                    primary: step.label, secondary: step.webOnly && !step.done ? l10n.t("setup-web-only") : nil,
                    showDivider: step.id != steps.last?.id, onTap: target.map { target in { go(target) } },
                    leading: {
                        MbIconImage(
                            name: step.done ? "circle-check" : "circle-dashed", size: 24, color: step.done ? theme.colors.mainText : theme.colors.fg2
                        )
                    },
                    trailing: { if target != nil { MbChevron() } }
                )
                .accessibilityValue(step.done ? l10n.t("setup-done") : "")
                .accessibilityIdentifier("home.setup.\(step.id.rawValue)")
            }
        }
    }
}
