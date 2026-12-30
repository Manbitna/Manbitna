import SwiftUI

// Port of Android `ui/components/Shell.kt` (012 header band and focused task frame).

/// On-main text colour for header band overlines and meta. Full strength: at 0.84 the text over the lattice
/// fell under 4.5:1 in dark mode (V10 audit); the size and weight keep it second to the title.
private let bandMutedOpacity = 1.0

/// Translucent white fill on the main colour (band buttons, meta chips). Light: at 0.12 a chip's white word fell
/// to about 4.5:1 on it, over the lattice under it (V10 audit).
private let bandFillOpacity = 0.08

/// The eight-point star tile of 012 R3 (56 by 56), same geometry as `static/img/lattice.svg`.
private func latticeTile() -> Path {
    var path = Path()
    path.move(to: CGPoint(x: 28, y: 14))
    path.addLine(to: CGPoint(x: 42, y: 28))
    path.addLine(to: CGPoint(x: 28, y: 42))
    path.addLine(to: CGPoint(x: 14, y: 28))
    path.closeSubpath()
    path.addRect(CGRect(x: 18.1, y: 18.1, width: 19.8, height: 19.8))
    let segments: [(CGFloat, CGFloat, CGFloat, CGFloat)] = [
        (28, 0, 28, 14), (28, 42, 28, 56), (0, 28, 14, 28), (42, 28, 56, 28),
        (0, 0, 18.1, 18.1), (56, 0, 37.9, 18.1), (0, 56, 18.1, 37.9), (56, 56, 37.9, 37.9),
        (0, 8, 8, 0), (48, 0, 56, 8), (56, 48, 48, 56), (8, 56, 0, 48),
    ]
    for (x1, y1, x2, y2) in segments {
        path.move(to: CGPoint(x: x1, y: y1))
        path.addLine(to: CGPoint(x: x2, y: y2))
    }
    return path
}

private struct MbLattice: View {
    let tint: Color
    let alpha: Double
    /// Rows end on the bottom edge, so a strip above a band continues the band's pattern.
    var fromBottom = false
    @Environment(\.layoutDirection) private var direction

    var body: some View {
        Canvas { context, size in
            let tile = latticeTile()
            let step: CGFloat = 56
            var y: CGFloat = fromBottom ? size.height - (size.height / step).rounded(.up) * step : 0
            while y < size.height {
                var x: CGFloat = 0
                while x < size.width {
                    context.stroke(tile.offsetBy(dx: x, dy: y), with: .color(tint.opacity(alpha)), lineWidth: 1)
                    x += step
                }
                y += step
            }
        }
        // Fades toward the inline end so text at the inline end stays on a calm ground.
        .mask(
            LinearGradient(
                colors: direction == .rightToLeft ? [.clear, .black] : [.black, .clear],
                startPoint: .leading, endPoint: .trailing
            )
        )
        .clipped()
        .accessibilityHidden(true)
    }
}

/// Header band · ترويسة (012 contracts/ui-screens.md): the school colour with the eight-point star
/// lattice tinted in the palette accent at the style's strength, faded toward the inline end (R3).
/// Draws behind the status bar; `content` sits below it.
struct MbHeaderBand<Content: View>: View {
    var bottomPadding: CGFloat = Tokens.Space.s5
    /// The inset rounded hero (028 M02) instead of the full-bleed band under the status bar.
    var card = false
    /// The band opens a scroll view (028 FR-035): a pull past the top shows more green and lattice above it, never
    /// a gap, and the refresh indicator is drawn in the band's text colour. The scroll view clips what is above.
    var stretches = false
    /// A bar with another band under it: its lattice rows end on its bottom edge, so the pattern runs on.
    var latticeFromBottom = false
    @ViewBuilder var content: () -> Content
    @Environment(\.mbTheme) private var theme

    /// Taller than any pull: the extension is drawn above the band and only shows while the page is pulled down.
    private static var reach: CGFloat { 2000 }

    var body: some View {
        let alpha = theme.style.latticeAlpha(dark: theme.colors.isDark)
        let band = VStack(alignment: .leading, spacing: 0, content: content)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.top, Tokens.Space.s2)
            .padding(.bottom, bottomPadding)
            .background {
                ZStack {
                    theme.colors.main
                    if alpha > 0 { MbLattice(tint: theme.colors.second, alpha: alpha, fromBottom: latticeFromBottom) }
                }
                .ignoresSafeArea(edges: card ? [] : .top)
            }
        if stretches && !card {
            band
                .background(alignment: .top) {
                    // Rows end on the band's top edge, so the lattice runs on unbroken; nothing scales (reduced motion).
                    ZStack {
                        theme.colors.main
                        if alpha > 0 { MbLattice(tint: theme.colors.second, alpha: alpha, fromBottom: true) }
                    }
                    .frame(height: Self.reach)
                    .offset(y: -Self.reach)
                    .accessibilityHidden(true)
                }
                .background(MbRefreshTint(color: UIColor(theme.colors.onMain)))
                .mbLightStatusBar()
        } else if card {
            band.clipShape(RoundedRectangle(cornerRadius: theme.radius.panel))
        } else {
            // Not clipped: a clip would cut the colour off under the status bar.
            band.mbLightStatusBar()
        }
    }
}

/// Tints the pull-to-refresh indicator of the scroll view this view sits in; SwiftUI's `refreshable` offers no
/// colour, and its grey disappears on the school colour.
private struct MbRefreshTint: UIViewRepresentable {
    let color: UIColor

    func makeUIView(context: Context) -> Probe { Probe() }

    func updateUIView(_ view: Probe, context: Context) {
        view.color = color
        view.apply()
    }

    final class Probe: UIView {
        var color: UIColor = .white

        override func didMoveToWindow() {
            super.didMoveToWindow()
            isUserInteractionEnabled = false
            apply()
            // `refreshable` may attach its control after this view joins the window.
            DispatchQueue.main.async { [weak self] in self?.apply() }
        }

        private var pulls: NSKeyValueObservation?

        func apply() {
            var view = superview
            while let current = view, !(current is UIScrollView) { view = current.superview }
            guard let scroll = view as? UIScrollView else { return }
            style(scroll)
            // The control can be attached after this view; a pull moves the offset, so style it then too.
            if pulls == nil {
                pulls = scroll.observe(\.contentOffset) { [weak self] scroll, _ in
                    MainActor.assumeIsolated { self?.style(scroll) }
                }
            }
        }

        private func style(_ scroll: UIScrollView) {
            guard let control = scroll.refreshControl else { return }
            if control.tintColor != color { control.tintColor = color }
            // Behind the content by default, where the stretched band would hide it.
            if control.layer.zPosition != 1 { control.layer.zPosition = 1 }
        }
    }
}

/// The header band's colour and lattice under the status bar, for a band at the top of a scroll view, whose
/// own background cannot reach the safe area. Put it in a top overlay of the scroll view: it takes the status
/// bar's height only where the scroll view touches the top safe area, and stays there when the page scrolls.
struct MbStatusBarBand: View {
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let alpha = theme.style.latticeAlpha(dark: theme.colors.isDark)
        GeometryReader { proxy in
            ZStack {
                theme.colors.main
                if alpha > 0 { MbLattice(tint: theme.colors.second, alpha: alpha, fromBottom: true) }
            }
            .frame(height: proxy.safeAreaInsets.top)
            .ignoresSafeArea(edges: .top)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .mbLightStatusBar()
    }
}

/// A 48-point translucent icon button for the header band (back, account, alerts).
struct MbBandButton: View {
    let icon: String
    let label: String
    /// Unread items, shown on the button's corner when positive.
    var count = 0
    let action: () -> Void
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    /// The icon does not grow with the text, so neither does its target.
    private let side = Tokens.Size.touchTarget

    var body: some View {
        Button(action: action) {
            MbIconImage(name: icon, size: 21, color: theme.colors.onMain)
                .frame(width: side, height: side)
                .background(theme.colors.onMain.opacity(bandFillOpacity), in: RoundedRectangle(cornerRadius: 14))
                .contentShape(RoundedRectangle(cornerRadius: 14))
                .overlay(alignment: .topTrailing) {
                    // Inverted: the usual `main` pill would disappear into the band.
                    if count > 0 {
                        Text(verbatim: digits.format(MbBadge.text(count: count)))
                            .mbText(theme.type.caption).monospacedDigit()
                            .foregroundStyle(theme.colors.mainText)
                            .padding(.horizontal, 5).frame(minWidth: 18, minHeight: 18)
                            .background(theme.colors.raised, in: Capsule())
                            .offset(x: 4, y: -4)
                    }
                }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(count > 0 ? "\(label) · \(digits.format(String(count)))" : label)
    }
}

/// The school row at the top of the office Home's app bar (028 M02, as the responsive web): logo, school name,
/// role and person, and a chevron. The whole row is one button that opens the account and school switch.
struct MbBandIdentity<Logo: View>: View {
    let schoolName: String
    let roleAndPerson: String
    let switchLabel: String
    let action: () -> Void
    /// Spotlight, at the end of the row (044).
    var search: (() -> Void)?
    @ViewBuilder var logo: () -> Logo
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .body) private var logoSide: CGFloat = 46

    var body: some View {
        if let search {
            // With the search button beside it, the name alone opens the switcher and there is no chevron (044).
            HStack(spacing: Tokens.Space.s3) {
                mark
                switcher { names }
                Spacer(minLength: 0)
                Button(action: search) {
                    MbIconImage(name: "search", size: Tokens.Size.iconLg, color: theme.colors.onMain)
                        .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(l10n.t("spotlight-open"))
                .accessibilityIdentifier("school-header.search")
            }
        } else {
            switcher {
                HStack(spacing: Tokens.Space.s3) {
                    mark
                    names.frame(maxWidth: .infinity, alignment: .leading)
                    MbIconImage(name: "chevron-down", size: 18, color: theme.colors.onMain)
                }
            }
        }
    }

    private var mark: some View {
        logo()
            .frame(width: logoSide, height: logoSide)
            .background(theme.colors.raised, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .clipShape(RoundedRectangle(cornerRadius: theme.radius.control))
    }

    private var names: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: schoolName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.onMain)
                .fixedSize(horizontal: false, vertical: true)
            if !roleAndPerson.isEmpty { MbBandMeta(text: roleAndPerson, lineLimit: 1) }
        }
    }

    private func switcher(@ViewBuilder _ label: () -> some View) -> some View {
        Button(action: action) {
            label()
                .frame(minHeight: Tokens.Size.touchTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityHint(switchLabel)
        .accessibilityIdentifier("school-header.switch")
    }
}

/// A small translucent chip inside the band (room, time, pupil count).
struct MbBandChip: View {
    let text: String
    let icon: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        HStack(spacing: 5) {
            MbIconImage(name: icon, size: 15, color: theme.colors.onMain)
            Text(verbatim: text).mbText(theme.type.small).lineLimit(1)
        }
        .foregroundStyle(theme.colors.onMain)
        .padding(.horizontal, 10)
        .frame(minHeight: 30)
        .background(theme.colors.onMain.opacity(bandFillOpacity), in: Capsule())
        .accessibilityElement(children: .combine)
    }
}

/// Overline and meta text on the band.
struct MbBandMeta: View {
    let text: String
    var lineLimit = 2
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.small)
            .foregroundStyle(theme.colors.onMain.opacity(bandMutedOpacity))
            .mbLineLimit(lineLimit)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// Band title in the heading face.
struct MbBandTitle: View {
    let text: String
    @Environment(\.mbTheme) private var theme

    var body: some View {
        Text(verbatim: text)
            .mbText(theme.type.title)
            .foregroundStyle(theme.colors.onMain)
            // Never cut off: at the largest text sizes a greeting wraps onto as many lines as it needs (017 FR-041).
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityAddTraits(.isHeader)
    }
}

/// Focused task frame · مهمة مركّزة (FR-018): header band with back and title, no tab bar, a
/// scrolling body and a sticky action bar kept in thumb reach.
struct MbTaskScaffold<BandActions: View, BandExtras: View, Content: View, ActionBar: View>: View {
    let title: String
    /// Pushed pages leave the back to the navigation bar; only a page that is not pushed passes one.
    var backLabel: String = ""
    var overline: String?
    var bandBottomPadding: CGFloat = Tokens.Space.s5
    var onBack: (() -> Void)?
    /// Icon buttons at the end of the title's row.
    @ViewBuilder var bandActions: () -> BandActions
    @ViewBuilder var bandExtras: () -> BandExtras
    @ViewBuilder var content: () -> Content
    @ViewBuilder var actionBar: () -> ActionBar
    @Environment(\.mbTheme) private var theme

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            ScrollView {
                LazyVStack(spacing: 0) {
                    MbHeaderBand(bottomPadding: bandBottomPadding, stretches: true) {
                        HStack(spacing: Tokens.Space.s3) {
                            if let onBack { MbBandButton(icon: "arrow-left", label: backLabel, action: onBack) }
                            VStack(alignment: .leading, spacing: 0) {
                                if let overline { MbBandMeta(text: overline) }
                                MbBandTitle(text: title)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            bandActions()
                        }
                        .padding(.top, Tokens.Space.s1)
                        bandExtras()
                    }
                    content()
                }
            }
            HStack(spacing: Tokens.Space.s3, content: actionBar)
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s3)
                .frame(maxWidth: .infinity)
                .background(colors.surface.shadow(.drop(color: colors.fg.opacity(0.12), radius: theme.elevation.raised, y: -1)))
        }
        .background(colors.bg)
    }
}

extension MbTaskScaffold where BandActions == EmptyView {
    init(
        title: String, backLabel: String = "", overline: String? = nil, bandBottomPadding: CGFloat = Tokens.Space.s5,
        onBack: (() -> Void)? = nil, @ViewBuilder bandExtras: @escaping () -> BandExtras,
        @ViewBuilder content: @escaping () -> Content, @ViewBuilder actionBar: @escaping () -> ActionBar
    ) {
        self.init(
            title: title, backLabel: backLabel, overline: overline, bandBottomPadding: bandBottomPadding, onBack: onBack,
            bandActions: { EmptyView() }, bandExtras: bandExtras, content: content, actionBar: actionBar
        )
    }
}

extension View {
    /// Lets a card overlap the band above it by `overlap` (progress card, today card).
    func pullUp(_ overlap: CGFloat) -> some View {
        offset(y: -overlap).padding(.bottom, -overlap)
    }

    /// Waha card: raised surface, the style's card radius, soft shadow.
    func mbCard() -> some View { modifier(MbCardModifier()) }
}

private struct MbCardModifier: ViewModifier {
    @Environment(\.mbTheme) private var theme

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: theme.radius.card)
        // The shadow belongs to the card's own shape: set on the whole view it is also drawn behind each line of text,
        // which dims the text's contrast (V10 audit).
        content
            .background {
                shape.fill(theme.colors.raised)
                    .shadow(color: theme.colors.fg.opacity(theme.elevation.card > 0 ? 0.1 : 0), radius: theme.elevation.card, y: theme.elevation.card / 2)
            }
    }
}

/// The name a page gives its navigation bar, for a record only the page knows (028 FR-038).
struct MbPageTitleKey: PreferenceKey {
    static let defaultValue: String? = nil
    static func reduce(value: inout String?, nextValue: () -> String?) { value = nextValue() ?? value }
}

extension View {
    /// Nil keeps the shell's standing name of the page.
    func mbPageTitle(_ text: String?) -> some View { preference(key: MbPageTitleKey.self, value: text) }
}

/// A choice under the page's name in the bar: what is chosen, and how to open the others (048 FR-021).
struct MbTitleMenu: Equatable {
    let label: String
    let open: () -> Void

    static func == (lhs: MbTitleMenu, rhs: MbTitleMenu) -> Bool { lhs.label == rhs.label }
}

struct MbTitleMenuKey: PreferenceKey {
    static var defaultValue: MbTitleMenu? { nil }
    static func reduce(value: inout MbTitleMenu?, nextValue: () -> MbTitleMenu?) { value = nextValue() ?? value }
}

/// Hands the bar the name its page gave itself, and the choice under it.
struct MbPageTitleReader<Content: View>: View {
    @ViewBuilder let content: (String?, MbTitleMenu?) -> Content
    @State private var title: String?
    @State private var menu: MbTitleMenu?

    var body: some View {
        content(title, menu)
            .onPreferenceChange(MbPageTitleKey.self) { title = $0 }
            .onPreferenceChange(MbTitleMenuKey.self) { menu = $0 }
    }
}

#Preview("Shell · RTL · Waha") {
    MbTaskScaffold(title: "تسجيل الحضور", backLabel: "رجوع", overline: "الصف الأول أ", onBack: {}) {
        HStack { MbBandChip(text: "قاعة 3", icon: "clock") }.padding(.top, 8)
    } content: {
        Text("محتوى").padding().frame(maxWidth: .infinity).mbCard().pullUp(16).padding()
    } actionBar: {
        MbButton("حفظ", size: .wide) {}
    }
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Shell · RTL · Daftar dark") {
    MbHeaderBand { MbBandMeta(text: "الصف الأول أ"); MbBandTitle(text: "الحضور") }
        .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
        .environment(\.layoutDirection, .rightToLeft)
}
