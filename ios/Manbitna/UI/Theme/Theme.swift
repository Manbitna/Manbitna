import SwiftUI

/// Port of Android `ui/theme/MbTheme.kt` (009, 012): the school's palette and style resolved for
/// light or dark, exposed to every `Mb*` component through the environment (FR-027).
enum MbAppearance: String, Sendable, CaseIterable {
    case system, light, dark

    init(api value: String?) { self = value.flatMap(MbAppearance.init(rawValue:)) ?? .system }

    func isDark(system: ColorScheme) -> Bool {
        switch self {
        case .system: system == .dark
        case .light: false
        case .dark: true
        }
    }
}

struct MbColors: Sendable, Equatable {
    var palette: Tokens.PaletteColors
    var neutrals: Tokens.Neutrals
    var status: Tokens.StatusColors
    var isDark: Bool

    var bg: Color { neutrals.bg }
    var surface: Color { neutrals.surface }
    var raised: Color { neutrals.raised }
    var fg: Color { neutrals.fg }
    var fg2: Color { neutrals.fg2 }
    var stone: Color { neutrals.stone }
    var line: Color { neutrals.line }
    var ink: Color { neutrals.ink }
    var onMain: Color { palette.onMain }
    var onStatus: Color { neutrals.onStatus }
    var scrim: Color { neutrals.scrim }
    var focus: Color { neutrals.focus }
    var main: Color { palette.main }
    var mainPressed: Color { palette.mainPressed }
    var mainTint: Color { palette.mainTint }
    var mainText: Color { palette.mainText }
    var second: Color { palette.second }
    var secondUi: Color { palette.secondUi }
    var present: Color { status.present }
    var absent: Color { status.absent }
    var late: Color { status.late }
    var excused: Color { status.excused }
    var unmarked: Color { status.unmarked }

    /// Null or unknown palette id resolves to ink (outside a school, 009 FR-001).
    static func resolve(paletteId: String?, dark: Bool, style: Tokens.Style = .default) -> MbColors {
        let palette = Tokens.palette(paletteId) ?? Tokens.inkPalette
        return MbColors(
            palette: dark ? palette.dark : palette.light,
            neutrals: dark ? style.neutralsDark : style.neutralsLight,
            status: dark ? Tokens.statusDark : Tokens.statusLight,
            isDark: dark
        )
    }
}

/// A text style: the font (scaled with Dynamic Type through `Font.custom`) and the extra line spacing
/// that reproduces the token's line height.
struct MbTextStyle: Sendable {
    var font: Font
    var lineSpacing: CGFloat

    init(_ token: Tokens.TextToken, family: Tokens.Typeface) {
        font = family.font(size: token.size, weight: token.weight)
        lineSpacing = max(0, token.lineHeight - token.size * 1.2)
    }
}

/// Headings (hero to heading) use the style's heading family, the rest its UI family (012 R2).
struct MbTypography: Sendable {
    var hero, display, title, heading, body, bodyStrong, small, caption, mono: MbTextStyle

    init(style: Tokens.Style) {
        let h = style.headingFamily, u = style.uiFamily
        hero = MbTextStyle(Tokens.TypeScale.hero, family: h)
        display = MbTextStyle(Tokens.TypeScale.display, family: h)
        title = MbTextStyle(Tokens.TypeScale.title, family: h)
        heading = MbTextStyle(Tokens.TypeScale.heading, family: h)
        body = MbTextStyle(Tokens.TypeScale.body, family: u)
        bodyStrong = MbTextStyle(Tokens.TypeScale.bodyStrong, family: u)
        small = MbTextStyle(Tokens.TypeScale.small, family: u)
        caption = MbTextStyle(Tokens.TypeScale.caption, family: u)
        var m = MbTextStyle(Tokens.TypeScale.mono, family: u)
        m.font = .system(size: Tokens.TypeScale.mono.size, design: .monospaced)
        mono = m
    }
}

struct MbTheme: Sendable {
    var paletteId: String?
    var style: Tokens.Style
    var colors: MbColors
    var type: MbTypography
    /// Shape and elevation follow the school style (012 R1).
    var radius: Tokens.StyleRadius { style.radius }
    var elevation: Tokens.StyleElevation { style.elevation }

    init(paletteId: String?, style: Tokens.Style = .default, dark: Bool) {
        self.paletteId = paletteId
        self.style = style
        colors = .resolve(paletteId: paletteId, dark: dark, style: style)
        type = MbTypography(style: style)
    }

    static let fallback = MbTheme(paletteId: nil, dark: false)
}

private struct MbThemeKey: EnvironmentKey {
    static let defaultValue = MbTheme.fallback
}

extension EnvironmentValues {
    var mbTheme: MbTheme {
        get { self[MbThemeKey.self] }
        set { self[MbThemeKey.self] = newValue }
    }
}

private struct MbThemeModifier: ViewModifier {
    var paletteId: String?
    var styleId: String?
    var appearance: MbAppearance
    @Environment(\.colorScheme) private var systemScheme

    func body(content: Content) -> some View {
        let dark = appearance.isDark(system: systemScheme)
        let theme = MbTheme(paletteId: paletteId, style: Tokens.Style.fromId(styleId) ?? .default, dark: dark)
        content
            .environment(\.mbTheme, theme)
            .preferredColorScheme(appearance == .system ? nil : (dark ? .dark : .light))
            .tint(theme.colors.main)
    }
}

/// A line limit that gives way at the accessibility text sizes: a person who chose the largest text reads the
/// whole sentence, not its first lines and an ellipsis (FR-025).
private struct MbLineLimit: ViewModifier {
    let limit: Int
    @Environment(\.dynamicTypeSize) private var typeSize

    func body(content: Content) -> some View {
        content.lineLimit(typeSize.isAccessibilitySize ? nil : limit)
    }
}

extension View {
    func mbLineLimit(_ limit: Int) -> some View {
        modifier(MbLineLimit(limit: limit))
    }

    /// The school's look for everything below (outside a school: `paletteId` nil, the ink palette).
    func mbTheme(paletteId: String?, styleId: String?, appearance: MbAppearance) -> some View {
        modifier(MbThemeModifier(paletteId: paletteId, styleId: styleId, appearance: appearance))
    }

    func mbText(_ style: MbTextStyle) -> some View {
        font(style.font).lineSpacing(style.lineSpacing)
    }
}
