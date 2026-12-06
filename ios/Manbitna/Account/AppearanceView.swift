import SwiftUI

/// Light, dark or follow the phone (P05, 009 FR-019). Saved on the account (`PATCH /me`), so the same
/// choice shows on every device; `onSelect` returns once the caller has asked the school.
struct AppearanceView: View {
    let current: MbAppearance
    var enabled = true
    let onSelect: (MbAppearance) -> Void

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbRadioGroup(
            legend: l10n.t("account-appearance"),
            options: [
                MbOption(id: MbAppearance.system.rawValue, label: l10n.t("appearance-system")),
                MbOption(id: MbAppearance.light.rawValue, label: l10n.t("appearance-light")),
                MbOption(id: MbAppearance.dark.rawValue, label: l10n.t("appearance-dark")),
            ],
            selectedId: current.rawValue, enabled: enabled,
            onSelect: { onSelect(MbAppearance(api: $0)) }
        )
    }
}

#Preview("Appearance · RTL") {
    @Previewable @State var appearance = MbAppearance.system
    AppearanceView(current: appearance) { appearance = $0 }
        .padding()
        .mbTheme(paletteId: nil, styleId: nil, appearance: .light)
        .environment(\.layoutDirection, .rightToLeft)
}
