import SwiftUI

// Port of Android `ui/components/Actions.kt` (009 components 1 to 3), plus the small drawing
// helpers every component file in this folder shares.

/// A glyph from `Icons.xcassets`, template-rendered in `color`. Hidden from VoiceOver: the control
/// around it carries the name (009 component 2).
struct MbIconImage: View {
    let name: String
    var size: CGFloat = Tokens.Size.iconMd
    var color: Color

    var body: some View {
        Image(name)
            .renderingMode(.template)
            .resizable()
            .scaledToFit()
            .frame(width: size, height: size)
            .foregroundStyle(color)
            .accessibilityHidden(true)
    }
}

/// A button style that tells its content whether it is pressed, so each component draws its own
/// pressed state from the theme (no system highlight).
struct MbPressStyle<Content: View>: ButtonStyle {
    let build: (_ pressed: Bool) -> Content

    func makeBody(configuration: Configuration) -> some View {
        build(configuration.isPressed)
    }
}

enum MbButtonVariant: Sendable, CaseIterable {
    case primary
    case secondary
    /// Tinted secondary action: school tint ground, school text (012 FR-032).
    case tinted
    case quiet
    case danger
    case dangerFill
}

enum MbButtonSize: Sendable {
    case `default`
    case wide
}

/// #1 Button · زر.
struct MbButton: View {
    let text: String
    var variant: MbButtonVariant = .primary
    /// An icon name from `Icons.xcassets`.
    var icon: String?
    var size: MbButtonSize = .default
    var loading = false
    var enabled = true
    let action: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var control = Tokens.Size.control
    @ScaledMetric(relativeTo: .body) private var controlLarge = Tokens.Size.controlLg

    init(
        _ text: String, variant: MbButtonVariant = .primary, icon: String? = nil, size: MbButtonSize = .default,
        loading: Bool = false, enabled: Bool = true, action: @escaping () -> Void
    ) {
        self.text = text
        self.variant = variant
        self.icon = icon
        self.size = size
        self.loading = loading
        self.enabled = enabled
        self.action = action
    }

    private var isActive: Bool { enabled && environmentEnabled }

    var body: some View {
        let look = MbButtonLook(colors: theme.colors, variant: variant, active: isActive)
        Button {
            if !loading { action() }
        } label: {
            EmptyView()
        }
        .buttonStyle(MbPressStyle { pressed in content(look: look, pressed: pressed) })
        .disabled(!isActive)
        .accessibilityLabel(text)
        .accessibilityValue(loading ? l10n.t("loading") : "")
    }

    private func content(look: MbButtonLook, pressed: Bool) -> some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.control)
        let wide = size == .wide
        let fg = look.foreground
        return HStack(spacing: Tokens.Space.s2) {
            if loading {
                MbSpinner(size: Tokens.Size.iconMd, color: fg)
            } else if let icon {
                MbIconImage(name: icon, color: fg)
            }
            Text(verbatim: text)
                .mbText(theme.type.bodyStrong)
                .underline(variant == .quiet && pressed)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(fg)
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
        .frame(minWidth: Tokens.Size.touchTarget, maxWidth: wide ? .infinity : nil, minHeight: wide ? controlLarge : control)
        .background(look.background(pressed: pressed), in: shape)
        .overlay {
            if let border = look.border {
                shape.strokeBorder(border, lineWidth: Tokens.Size.hair)
            }
        }
        .contentShape(shape)
        .accessibilityHidden(true)
    }
}

/// The colours of one button variant and state.
struct MbButtonLook {
    let colors: MbColors
    let variant: MbButtonVariant
    let active: Bool

    func background(pressed: Bool) -> Color {
        guard active else { return colors.surface }
        switch variant {
        case .primary: return pressed ? colors.mainPressed : colors.main
        case .dangerFill: return colors.absent
        case .quiet: return pressed ? colors.surface : .clear
        case .tinted: return pressed ? colors.mainTint.opacity(0.8) : colors.mainTint
        case .secondary, .danger: return pressed ? colors.neutrals.sunken : colors.raised
        }
    }

    var foreground: Color {
        guard active else { return colors.stone }
        switch variant {
        case .primary: return colors.onMain
        case .dangerFill: return colors.onStatus
        case .quiet, .tinted: return colors.mainText
        case .danger: return colors.absent
        case .secondary: return colors.fg
        }
    }

    var border: Color? {
        guard active else { return nil }
        switch variant {
        case .secondary: return colors.neutrals.lineStrong
        case .danger: return colors.absent
        default: return nil
        }
    }
}

enum MbIconButtonVariant: Sendable {
    case plain
    case onMain
    case danger
}

/// #2 Icon button · زر أيقونة. A 48-point square target; the accessible name is mandatory.
struct MbIconButton: View {
    let icon: String
    let label: String
    var variant: MbIconButtonVariant = .plain
    var badgeCount: Int?
    var showBadgeDot = false
    var enabled = true
    let action: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.isEnabled) private var environmentEnabled
    /// The icon does not grow with the text, so neither does its target: scaled it would take 100 points at the largest size.
    private let target = Tokens.Size.touchTarget

    init(
        icon: String, label: String, variant: MbIconButtonVariant = .plain, badgeCount: Int? = nil,
        showBadgeDot: Bool = false, enabled: Bool = true, action: @escaping () -> Void
    ) {
        self.icon = icon
        self.label = label
        self.variant = variant
        self.badgeCount = badgeCount
        self.showBadgeDot = showBadgeDot
        self.enabled = enabled
        self.action = action
    }

    private var isActive: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        let tint = !isActive ? colors.stone : (variant == .onMain ? colors.onMain : variant == .danger ? colors.absent : colors.fg)
        Button(action: action) { EmptyView() }
            .buttonStyle(MbPressStyle { pressed in
                ZStack {
                    Circle().fill(pressed && isActive ? colors.surface : .clear)
                    MbIconImage(name: icon, size: Tokens.Size.iconLg, color: tint)
                }
                .frame(width: target, height: target)
                .overlay(alignment: .topTrailing) { badge }
                .contentShape(Circle())
                .accessibilityHidden(true)
            })
            .disabled(!isActive)
            .accessibilityLabel(label)
            .accessibilityValue((badgeCount ?? 0) > 0 ? l10n.t("android-unread-count", badgeCount ?? 0) : "")
    }

    @ViewBuilder private var badge: some View {
        if let badgeCount, badgeCount > 0 {
            // The icon does not grow with the text, so neither does the badge: grown, it covers the icon.
            MbBadge(count: badgeCount).dynamicTypeSize(...DynamicTypeSize.large).padding(.top, 4).padding(.trailing, 4)
        } else if showBadgeDot {
            MbBadge(count: nil).padding(.top, 8).padding(.trailing, 8)
        }
    }
}

/// #3 Link · رابط. Underlined in `main_text`; a 48-point target.
struct MbLink: View {
    let text: String
    var enabled = true
    let action: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.isEnabled) private var environmentEnabled
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    init(_ text: String, enabled: Bool = true, action: @escaping () -> Void) {
        self.text = text
        self.enabled = enabled
        self.action = action
    }

    private var isActive: Bool { enabled && environmentEnabled }

    var body: some View {
        let colors = theme.colors
        Button(action: action) { EmptyView() }
            .buttonStyle(MbPressStyle { pressed in
                Text(verbatim: text)
                    .mbText(theme.type.body)
                    .underline()
                    .foregroundStyle(!isActive ? colors.stone : (pressed ? colors.mainPressed : colors.mainText))
                    .padding(.horizontal, Tokens.Space.s1)
                    .frame(minWidth: target, minHeight: target, alignment: .leading)
                    .contentShape(Rectangle())
                    .accessibilityHidden(true)
            })
            .disabled(!isActive)
            .accessibilityLabel(text)
            .accessibilityAddTraits(.isLink)
    }
}

#Preview("Actions · RTL · Waha") {
    VStack(alignment: .leading, spacing: 12) {
        MbButton("حفظ") {}
        MbButton("إلغاء", variant: .secondary) {}
        MbButton("تحديد", variant: .tinted, icon: "check") {}
        MbButton("حذف", variant: .danger) {}
        MbButton("جارٍ الحفظ", size: .wide, loading: true) {}
        MbButton("معطّل", enabled: false) {}
        HStack {
            MbIconButton(icon: "bell", label: "التنبيهات", badgeCount: 3) {}
            MbIconButton(icon: "search", label: "بحث") {}
            MbLink("عرض الكل") {}
        }
    }
    .padding()
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Actions · RTL · Daftar dark") {
    VStack(alignment: .leading, spacing: 12) {
        MbButton("حفظ") {}
        MbButton("إلغاء", variant: .secondary) {}
        MbIconButton(icon: "bell", label: "التنبيهات", showBadgeDot: true) {}
    }
    .padding()
    .background(Color.black)
    .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
    .environment(\.layoutDirection, .rightToLeft)
}

/// One row of buttons, the primary last; give each `size: .wide` so that they share the width (DESIGN.md "Never
/// stack buttons"). Stacked at accessibility text sizes instead of shrinking their words. `more` holds what does
/// not fit beside them, and anything destructive, behind «⋮» at the start.
struct MbButtonRow<Content: View>: View {
    var more: [MbDataAction]
    let content: Content

    @State private var menu = false
    @Environment(\.l10n) private var l10n
    @Environment(\.dynamicTypeSize) private var typeSize

    init(more: [MbDataAction] = [], @ViewBuilder content: () -> Content) {
        self.more = more
        self.content = content()
    }

    var body: some View {
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(alignment: .top, spacing: Tokens.Space.s2))
        layout {
            if !more.isEmpty {
                MbIconButton(icon: "ellipsis-vertical", label: l10n.t("nav-more")) { menu = true }
                    .accessibilityIdentifier("buttons.more")
            }
            content
        }
        .mbBottomSheet(isPresented: $menu, title: l10n.t("nav-more")) {
            MbRowMenu(row: MbDataRow(id: "", title: "", menu: more)) { menu = false }
        }
    }
}

/// The end of a sheet: Cancel beside its one action (DESIGN.md "Never stack buttons").
struct MbSheetButtons: View {
    let confirm: String
    var loading = false
    var enabled = true
    var danger = false
    let onConfirm: () -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        MbButtonRow {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
            MbButton(confirm, variant: danger ? .dangerFill : .primary, size: .wide, loading: loading, enabled: enabled, action: onConfirm)
        }
    }
}
