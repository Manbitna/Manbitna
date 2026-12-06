import SwiftUI

// Port of Android `ui/components/Branding.kt` (009 component 15).

/// #15 Branding picker · اختيار هوية المدرسة. A grid of palette tiles (the mark in the palette's
/// colours and its name) and a live preview: school header, a notice line and a primary button.
/// Only offered palettes show, plus the current one if it was retired.
struct MbBrandingPicker: View {
    let selectedPaletteId: String
    var columns = 2
    var palettes: [Tokens.Palette] = Tokens.palettes
    let schoolName: String
    var roleAndPerson = ""
    /// The preview's notice line; the branding preview notice when nil.
    var noticeText: String?
    /// The preview's button; the branding preview button when nil.
    var buttonLabel: String?
    let onSelectPalette: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    var body: some View {
        let colors = theme.colors
        let visible = palettes.filter { $0.offered || $0.id == selectedPaletteId }
        VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            Text(verbatim: l10n.t("setting-palette")).mbText(theme.type.heading).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
            LazyVGrid(
                columns: Array(repeating: GridItem(.flexible(), spacing: Tokens.Space.s2), count: max(1, columns)),
                spacing: Tokens.Space.s2
            ) {
                ForEach(visible) { palette in tile(palette) }
            }
            .accessibilityElement(children: .contain)
            Text(verbatim: l10n.t("branding-preview-label")).mbText(theme.type.heading).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
            preview
        }
    }

    private func name(_ palette: Tokens.Palette) -> String {
        l10n.language == .ar ? palette.nameAr : palette.nameEn
    }

    private func tile(_ palette: Tokens.Palette) -> some View {
        let colors = theme.colors
        let selected = palette.id == selectedPaletteId
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        return Button { onSelectPalette(palette.id) } label: {
            HStack(spacing: Tokens.Space.s2) {
                MbMark(kind: .school, size: 28, palette: palette)
                Text(verbatim: name(palette)).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, Tokens.Space.s3)
            .padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: target)
            .background(colors.bg, in: shape)
            .overlay(shape.strokeBorder(selected ? colors.fg : colors.stone, lineWidth: selected ? Tokens.Size.focusRing : Tokens.Size.hair))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name(palette))
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    @ViewBuilder private var preview: some View {
        let previewTheme = MbTheme(paletteId: selectedPaletteId, style: theme.style, dark: theme.colors.isDark)
        let colors = previewTheme.colors
        let shape = RoundedRectangle(cornerRadius: previewTheme.radius.panel)
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSchoolHeader(schoolName: schoolName, roleAndPerson: roleAndPerson, onSwitch: {})
                .allowsHitTesting(false)
            HStack(spacing: Tokens.Space.s2) {
                MbBadge(count: nil)
                Text(verbatim: noticeText ?? l10n.t("branding-preview-notice"))
                    .mbText(previewTheme.type.body).foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(Tokens.Space.s3)
            .background(colors.surface, in: RoundedRectangle(cornerRadius: previewTheme.radius.control))
            MbButton(buttonLabel ?? l10n.t("branding-preview-button")) {}
                .allowsHitTesting(false)
        }
        .padding(Tokens.Space.s3)
        .background(colors.bg, in: shape)
        .overlay(shape.strokeBorder(colors.line, lineWidth: Tokens.Size.hair))
        .environment(\.mbTheme, previewTheme)
        .accessibilityElement(children: .combine)
    }
}

#Preview("Branding · RTL · Waha") {
    MbBrandingPicker(
        selectedPaletteId: Tokens.palettes.first?.id ?? "", schoolName: "مدرسة السدر",
        roleAndPerson: "مدير المدرسة · عبد الرحمن بن سالم"
    ) { _ in }
        .padding()
        .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
        .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Branding · RTL · Daftar dark") {
    MbBrandingPicker(selectedPaletteId: Tokens.palettes.first?.id ?? "", schoolName: "مدرسة السدر") { _ in }
        .padding()
        .background(Color.black)
        .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
        .environment(\.layoutDirection, .rightToLeft)
}
