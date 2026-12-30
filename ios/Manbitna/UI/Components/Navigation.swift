import SwiftUI

// Port of Android `ui/components/Navigation.kt` (009 components 16 to 21). The side navigation is the
// drawer on phones.

enum MbSchoolHeaderVariant: Sendable {
    case full
    case compact
}

/// #16 School header · ترويسة المدرسة. At the start the school mark (or its logo), then the school name
/// (two lines at most, never cut mid-word) and the person's role and name; tapping the name or the
/// chevron opens the context switcher.
struct MbSchoolHeader<Logo: View, Actions: View>: View {
    let schoolName: String
    var roleAndPerson = ""
    var variant: MbSchoolHeaderVariant = .full
    /// The switch trigger's name; "switch school or role" when nil.
    var switchLabel: String?
    var hasLogo = false
    /// Off to read `roleAndPerson` out without drawing it (the office header of 028).
    var showsRole = true
    let onSwitch: () -> Void
    let logo: Logo
    let actions: Actions

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.mbSurfaceFill) private var surfaceFill
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    init(
        schoolName: String, roleAndPerson: String = "", variant: MbSchoolHeaderVariant = .full,
        switchLabel: String? = nil, hasLogo: Bool = false, showsRole: Bool = true, onSwitch: @escaping () -> Void,
        @ViewBuilder logo: () -> Logo, @ViewBuilder actions: () -> Actions
    ) {
        self.schoolName = schoolName
        self.roleAndPerson = roleAndPerson
        self.variant = variant
        self.switchLabel = switchLabel
        self.hasLogo = hasLogo
        self.showsRole = showsRole
        self.onSwitch = onSwitch
        self.logo = logo()
        self.actions = actions()
    }

    var body: some View {
        let colors = theme.colors
        let markSize: CGFloat = variant == .compact ? 28 : 36
        // At accessibility text sizes the actions take a row of their own, so the school and role stay readable.
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .trailing, spacing: Tokens.Space.s2))
            : AnyLayout(HStackLayout(spacing: Tokens.Space.s3))
        layout {
            HStack(spacing: Tokens.Space.s3) {
                // The mark has a name ("Logo of the school"): an image without one is reported by the audit.
                if hasLogo {
                    MbMark(kind: .logo, size: markSize, contentDescription: l10n.t("logo-alt", schoolName), logoContent: AnyView(logo))
                } else {
                    MbMark(kind: .school, size: markSize, contentDescription: l10n.t("logo-alt", schoolName))
                }
                Button(action: onSwitch) {
                    // The name and the chevron are one target.
                    EmptyView()
                }
                .buttonStyle(MbPressStyle { pressed in switchRow(pressed: pressed) })
                .accessibilityLabel("\(schoolName) · \(switchLabel ?? l10n.t("nav-switch-context"))")
                .accessibilityValue(variant == .full ? roleAndPerson : "")
                .accessibilityIdentifier("school-header.switch")
                // The header stops growing with the text in the shell: a long press shows it large.
                .accessibilityShowsLargeContentViewer {
                    VStack(spacing: Tokens.Space.s1) {
                        Text(verbatim: schoolName)
                        if variant == .full, !roleAndPerson.isEmpty { Text(verbatim: roleAndPerson) }
                    }
                }
            }
            HStack(spacing: Tokens.Space.s3) { actions }
        }
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.vertical, Tokens.Space.s2)
        .frame(maxWidth: .infinity)
        .background(surfaceFill ?? colors.bg)
    }

    private func switchRow(pressed: Bool) -> some View {
        let colors = theme.colors
        return HStack(spacing: Tokens.Space.s2) {
            VStack(alignment: .leading, spacing: 0) {
                Text(verbatim: schoolName).mbText(theme.type.bodyStrong).foregroundStyle(colors.fg).mbLineLimit(2)
                if variant == .full, showsRole, !roleAndPerson.isEmpty {
                    Text(verbatim: roleAndPerson).mbText(theme.type.small).foregroundStyle(colors.fg2).mbLineLimit(2)
                }
            }
            // Its height is what the lines need: squeezed by the page below, the name was cut with "…".
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            MbIconImage(name: "chevron-down", color: colors.fg2)
        }
        .frame(minHeight: target)
        .background(pressed ? colors.surface : .clear)
        .contentShape(Rectangle())
        .accessibilityHidden(true)
    }
}

extension MbSchoolHeader where Logo == EmptyView, Actions == EmptyView {
    init(
        schoolName: String, roleAndPerson: String = "", variant: MbSchoolHeaderVariant = .full,
        switchLabel: String? = nil, onSwitch: @escaping () -> Void
    ) {
        self.init(
            schoolName: schoolName, roleAndPerson: roleAndPerson, variant: variant, switchLabel: switchLabel,
            onSwitch: onSwitch, logo: { EmptyView() }, actions: { EmptyView() }
        )
    }
}

extension MbSchoolHeader where Logo == EmptyView {
    init(
        schoolName: String, roleAndPerson: String = "", variant: MbSchoolHeaderVariant = .full,
        switchLabel: String? = nil, onSwitch: @escaping () -> Void, @ViewBuilder actions: () -> Actions
    ) {
        self.init(
            schoolName: schoolName, roleAndPerson: roleAndPerson, variant: variant, switchLabel: switchLabel,
            onSwitch: onSwitch, logo: { EmptyView() }, actions: actions
        )
    }
}

struct MbMembershipItem: Identifiable, Equatable, Sendable {
    let id: String
    let schoolName: String
    let roleLabel: String
    let personName: String
    var palette: Tokens.Palette?
    var current = false

    init(id: String, schoolName: String, roleLabel: String, personName: String, palette: Tokens.Palette? = nil, current: Bool = false) {
        self.id = id
        self.schoolName = schoolName
        self.roleLabel = roleLabel
        self.personName = personName
        self.palette = palette
        self.current = current
    }
}

/// #17 Context switcher · تبديل السياق. The content of a bottom sheet listing the memberships (school
/// mark, school, role and person; the current row is `main_tint` with a check), then account, sign out
/// and the small Manbitna endorsement. Present it with `.mbContextSwitcher(isPresented:…)`.
struct MbContextSwitcher: View {
    let memberships: [MbMembershipItem]
    /// The sheet's title; "switch school or role" when nil.
    var title: String?
    var accountLabel: String?
    var signOutLabel: String?
    var endorsement: String?
    var onAccount: (() -> Void)?
    var onSignOut: (() -> Void)?
    let onSelect: (MbMembershipItem) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: 0) {
            Text(verbatim: title ?? l10n.t("nav-switch-context"))
                .mbText(theme.type.heading).foregroundStyle(colors.fg)
                .accessibilityAddTraits(.isHeader)
                .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s4)
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(memberships) { membership in
                        MbListRow(
                            primary: membership.schoolName,
                            secondary: "\(membership.roleLabel) · \(membership.personName)",
                            selected: membership.current,
                            onTap: { onSelect(membership) },
                            leading: { MbMark(kind: .school, size: 28, palette: membership.palette) },
                            trailing: {
                                if membership.current {
                                    MbIconImage(name: "check", color: colors.mainText)
                                        .accessibilityLabel(l10n.t("context-current"))
                                        .accessibilityHidden(false)
                                }
                            }
                        )
                    }
                    if let onAccount {
                        MbListRow(
                            primary: accountLabel ?? l10n.t("nav-account"), onTap: onAccount,
                            leading: { MbIconImage(name: "user", color: colors.fg2) }
                        )
                    }
                    if let onSignOut {
                        MbListRow(
                            primary: signOutLabel ?? l10n.t("action-sign-out"), showDivider: false, onTap: onSignOut,
                            leading: { MbIconImage(name: "log-out", color: colors.fg2) }
                        )
                    }
                    Text(verbatim: endorsement ?? l10n.t("provider-endorsement"))
                        .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                        .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s3)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(colors.raised)
    }
}

extension View {
    /// Presents the context switcher as a bottom sheet (the phone's place for it).
    func mbContextSwitcher(
        isPresented: Binding<Bool>, memberships: [MbMembershipItem], title: String? = nil,
        accountLabel: String? = nil, signOutLabel: String? = nil, endorsement: String? = nil,
        onAccount: (() -> Void)? = nil, onSignOut: (() -> Void)? = nil,
        onSelect: @escaping (MbMembershipItem) -> Void
    ) -> some View {
        modifier(MbContextSwitcherSheet(
            isPresented: isPresented,
            switcher: MbContextSwitcher(
                memberships: memberships, title: title, accountLabel: accountLabel, signOutLabel: signOutLabel,
                endorsement: endorsement, onAccount: onAccount, onSignOut: onSignOut, onSelect: onSelect
            )
        ))
    }
}

private struct MbContextSwitcherSheet: ViewModifier {
    @Binding var isPresented: Bool
    let switcher: MbContextSwitcher
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    func body(content: Content) -> some View {
        content.sheet(isPresented: $isPresented) {
            switcher
                .mbSheetRoot()
                .environment(\.mbTheme, theme)
                .environment(\.l10n, l10n)
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
        }
    }
}

struct MbTabItem: Identifiable, Equatable, Sendable {
    let id: String
    let label: String
    var badgeCount: Int?

    init(id: String, label: String, badgeCount: Int? = nil) {
        self.id = id
        self.label = label
        self.badgeCount = badgeCount
    }
}

/// #18 Tabs · تبويبات. Scrolls horizontally when there are many, never wraps; the selected tab has `fg`
/// text, weight 600 and a 2-point `main` underline, and is scrolled into view.
struct MbTabs: View {
    let tabs: [MbTabItem]
    let selectedId: String
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ScaledMetric(relativeTo: .body) private var target = Tokens.Size.touchTarget

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 0) {
                        ForEach(tabs) { tab in self.tab(tab).id(tab.id) }
                    }
                }
                .onAppear { proxy.scrollTo(selectedId, anchor: .center) }
                .onChange(of: selectedId) { _, id in
                    if reduceMotion {
                        proxy.scrollTo(id, anchor: .center)
                    } else {
                        withAnimation(Tokens.Motion.ease.animation(duration: Double(Tokens.Motion.baseMs) / 1000)) {
                            proxy.scrollTo(id, anchor: .center)
                        }
                    }
                }
            }
            MbHairline()
        }
        .background(colors.bg)
        .accessibilityElement(children: .contain)
    }

    private func tab(_ tab: MbTabItem) -> some View {
        let colors = theme.colors
        let selected = tab.id == selectedId
        return Button { onSelect(tab.id) } label: {
            VStack(spacing: 0) {
                HStack(spacing: Tokens.Space.s2) {
                    Text(verbatim: tab.label)
                        .mbText(theme.type.body).fontWeight(selected ? .semibold : .regular)
                        .foregroundStyle(selected ? colors.fg : colors.fg2)
                        .lineLimit(1)
                    if let count = tab.badgeCount, count > 0 { MbBadge(count: count) }
                }
                .padding(.horizontal, Tokens.Space.s4)
                .padding(.vertical, Tokens.Space.s3)
                .frame(minWidth: target, minHeight: target)
                Rectangle().fill(selected ? colors.main : .clear).frame(height: Tokens.Size.tabIndicator)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(unreadName(tab.label, count: tab.badgeCount))
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }

    private func unreadName(_ label: String, count: Int?) -> String {
        guard let count, count > 0 else { return label }
        return "\(label)، \(l10n.t("android-unread-count", count))"
    }
}

struct MbNavItem: Identifiable, Equatable, Sendable {
    let id: String
    let label: String
    /// An icon name from `Icons.xcassets`.
    let icon: String
    var badgeCount: Int?
    var badgeDescription: String?
    /// Filled with the school colour (the scanner, 028 M01).
    var emphasised = false

    init(id: String, label: String, icon: String, badgeCount: Int? = nil, badgeDescription: String? = nil, emphasised: Bool = false) {
        self.emphasised = emphasised
        self.id = id
        self.label = label
        self.icon = icon
        self.badgeCount = badgeCount
        self.badgeDescription = badgeDescription
    }

    /// What VoiceOver says for the item: the caller's description, else the label and the unread count.
    func accessibleName(unread: (Int) -> String) -> String {
        if let badgeDescription { return badgeDescription }
        if let badgeCount, badgeCount > 0 { return "\(label)، \(unread(badgeCount))" }
        return label
    }
}

/// #19 Bottom tab bar · شريط التنقل السفلي. Three to five destinations: an icon above a caption, the
/// selected one on a `main_tint` pill with a `main_text` semibold caption, an optional count badge; the
/// scanner is a `main` disc in line with the others, so it never covers the page above. Place it with
/// `safeAreaInset(edge: .bottom)`; it extends under the home indicator.
///
/// Like Apple's tab bar, the bar stops growing at `xxxLarge`: at the accessibility sizes a caption would
/// break inside a word and the bar would take most of the screen. Each item offers the Large Content
/// Viewer (a long press shows icon and label large); the page above keeps the full Dynamic Type.
struct MbBottomBar: View {
    let items: [MbNavItem]
    let selectedId: String
    let onSelect: (String) -> Void

    var body: some View {
        MbBottomBarContent(items: items, selectedId: selectedId, onSelect: onSelect)
            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }
}

private struct MbBottomBarContent: View {
    let items: [MbNavItem]
    let selectedId: String
    let onSelect: (String) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The scanner's disc, and the height of every icon slot so the captions share one line.
    @ScaledMetric(relativeTo: .caption) private var slot: CGFloat = 44
    @ScaledMetric(relativeTo: .caption) private var indicatorWidth: CGFloat = 64
    @ScaledMetric(relativeTo: .caption) private var indicatorHeight: CGFloat = 36

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            MbHairline()
            HStack(alignment: .top, spacing: 0) {
                ForEach(items) { item in self.item(item) }
            }
            .padding(.horizontal, Tokens.Space.s1)
            .padding(.top, Tokens.Space.s2)
            .padding(.bottom, Tokens.Space.s1)
        }
        .background(colors.raised.ignoresSafeArea(edges: .bottom))
        .accessibilityElement(children: .contain)
        .animation(reduceMotion ? nil : Tokens.Motion.ease.animation(duration: Double(Tokens.Motion.baseMs) / 1000), value: selectedId)
    }

    private func item(_ item: MbNavItem) -> some View {
        let colors = theme.colors
        let selected = item.id == selectedId
        let ink = selected ? colors.mainText : colors.fg2
        return Button { onSelect(item.id) } label: {
            VStack(spacing: Tokens.Space.s1) {
                ZStack {
                    if item.emphasised {
                        // The scanner: a school-coloured disc, whether selected or not (028 M01).
                        Circle().fill(colors.main).frame(width: slot, height: slot)
                        MbIconImage(name: item.icon, size: Tokens.Size.iconLg, color: colors.onMain)
                    } else {
                        // The selected destination: a tinted pill behind its icon.
                        Capsule().fill(selected ? colors.mainTint : .clear)
                            // At most this wide: five items at the largest bar text leave less (017 FR-041).
                            .frame(maxWidth: indicatorWidth).frame(height: indicatorHeight)
                        MbIconImage(name: item.icon, size: Tokens.Size.iconLg, color: ink)
                            .overlay(alignment: .topTrailing) {
                                if let count = item.badgeCount, count > 0 { MbBadge(count: count).fixedSize().offset(x: 10, y: -6) }
                            }
                    }
                }
                .frame(height: slot)
                Text(verbatim: item.label)
                    .mbText(theme.type.caption).fontWeight(selected ? .semibold : .regular).foregroundStyle(ink)
                    .lineLimit(2).multilineTextAlignment(.center)
                    .padding(.horizontal, 2)
            }
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.touchTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(item.accessibleName { l10n.t("android-unread-count", $0) })
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .accessibilityShowsLargeContentViewer {
            VStack(spacing: Tokens.Space.s2) {
                MbIconImage(name: item.icon, size: Tokens.Size.iconLg, color: colors.fg)
                Text(verbatim: item.label)
            }
        }
    }
}

/// One run of the side navigation under a heading (`title` nil for the unlabelled first run).
struct MbNavSection: Identifiable, Equatable, Sendable {
    let id: String
    var title: String?
    var items: [MbNavItem]
}

/// #20 Side navigation · القائمة الجانبية. On phones it is the drawer (`.mbNavigationDrawer`): at least 248
/// points wide (it grows with the text size, never past 86% of the screen) on `surface`, the compact school
/// header, a search entry, the sections of the web side navigation (012 FR-015) with their headings, 48-point
/// item rows (`selected`: `bg` fill, weight 600, a 2-point `main` bar on the start edge), then the footer items
/// and the endorsement. The whole list scrolls as one: nothing is pinned, so no blank band opens between a
/// short list and its footer (017 FR-037).
struct MbNavigationRail: View {
    static let width: CGFloat = 248

    let schoolName: String
    let sections: [MbNavSection]
    let selectedId: String
    /// The search entry's label; nil hides the entry.
    var searchLabel: String?
    var footerItems: [MbNavItem] = []
    var endorsement: String?
    var onSearch: (() -> Void)?
    let onSelect: (String) -> Void
    let onSwitchSchool: () -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .body) private var scaledWidth = MbNavigationRail.width

    var body: some View {
        let colors = theme.colors
        VStack(alignment: .leading, spacing: 0) {
            MbSchoolHeader(schoolName: schoolName, variant: .compact, onSwitch: onSwitchSchool)
            Spacer().frame(height: Tokens.Space.s2)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if let searchLabel, let onSearch { searchRow(searchLabel, onSearch) }
                    ForEach(sections) { section in
                        if let title = section.title {
                            Text(verbatim: title)
                                .mbText(theme.type.small).fontWeight(.semibold).foregroundStyle(colors.fg2)
                                .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s3)
                                .padding(.bottom, Tokens.Space.s1)
                                .accessibilityAddTraits(.isHeader)
                        }
                        ForEach(section.items) { item in row(item) }
                    }
                    if !footerItems.isEmpty { MbHairline().padding(.vertical, Tokens.Space.s2) }
                    ForEach(footerItems) { item in row(item) }
                    Text(verbatim: endorsement ?? l10n.t("provider-endorsement"))
                        .mbText(theme.type.caption).foregroundStyle(colors.fg2)
                        .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s3)
                }
            }
        }
        .padding(.vertical, Tokens.Space.s3)
        .containerRelativeFrame(.horizontal) { screen, _ in min(max(scaledWidth, Self.width), screen * 0.86) }
        .frame(maxHeight: .infinity, alignment: .top)
        .background(colors.surface.ignoresSafeArea())
        .accessibilityElement(children: .contain)
    }

    private func searchRow(_ label: String, _ action: @escaping () -> Void) -> some View {
        let colors = theme.colors
        return Button(action: action) {
            HStack(spacing: Tokens.Space.s3) {
                MbIconImage(name: "search", color: colors.fg2)
                Text(verbatim: label).mbText(theme.type.body).foregroundStyle(colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, Tokens.Space.s3).padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: Tokens.Size.touchTarget)
            .background(colors.bg, in: RoundedRectangle(cornerRadius: theme.radius.control))
            .overlay { RoundedRectangle(cornerRadius: theme.radius.control).strokeBorder(colors.neutrals.lineStrong, lineWidth: Tokens.Size.hair) }
            .padding(.horizontal, Tokens.Space.s3).padding(.bottom, Tokens.Space.s2)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isSearchField)
        .accessibilityIdentifier("drawer.search")
    }

    private func row(_ item: MbNavItem) -> some View {
        let colors = theme.colors
        let selected = item.id == selectedId
        let ink = selected ? colors.fg : colors.fg2
        return Button { onSelect(item.id) } label: {
            HStack(spacing: 0) {
                Rectangle().fill(selected ? colors.main : .clear).frame(width: Tokens.Size.tabIndicator)
                HStack(spacing: Tokens.Space.s3) {
                    MbIconImage(name: item.icon, color: ink)
                    Text(verbatim: item.label)
                        .mbText(theme.type.body).fontWeight(selected ? .semibold : .regular)
                        .foregroundStyle(ink)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if let count = item.badgeCount, count > 0 { MbBadge(count: count) }
                }
                .padding(.horizontal, Tokens.Space.s3)
                .padding(.vertical, Tokens.Space.s2)
            }
            .frame(minHeight: Tokens.Size.touchTarget)
            .background(selected ? colors.bg : .clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(item.accessibleName { l10n.t("android-unread-count", $0) })
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .accessibilityIdentifier("drawer.\(item.id)")
    }
}

extension View {
    /// Slides the side navigation in from the start edge over a scrim; a tap on the scrim, or the
    /// VoiceOver escape gesture, closes it. With Reduce Motion it appears without sliding.
    func mbNavigationDrawer<Drawer: View>(isPresented: Binding<Bool>, @ViewBuilder drawer: @escaping () -> Drawer) -> some View {
        modifier(MbNavigationDrawerModifier(isPresented: isPresented, drawer: drawer))
    }
}

private struct MbNavigationDrawerModifier<Drawer: View>: ViewModifier {
    @Binding var isPresented: Bool
    let drawer: () -> Drawer
    @Environment(\.mbTheme) private var theme
    @Environment(\.layoutDirection) private var direction
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .accessibilityHidden(isPresented)
            .overlay {
                ZStack(alignment: .leading) {
                    if isPresented {
                        theme.colors.scrim.ignoresSafeArea()
                            .onTapGesture { isPresented = false }
                            .accessibilityHidden(true)
                            .transition(.opacity)
                        drawer()
                            .transition(reduceMotion ? .opacity : .move(edge: .leading))
                            .accessibilityAddTraits(.isModal)
                            .accessibilityAction(.escape) { isPresented = false }
                    }
                }
                .animation(
                    reduceMotion ? nil : Tokens.Motion.ease.animation(duration: Double(Tokens.Motion.baseMs) / 1000),
                    value: isPresented
                )
            }
    }
}

/// #21 Page header · رأس الصفحة. A back button at the start (mirrored), the title (`title`, or
/// `display` on a home screen), an optional subtitle and up to two actions at the end; a 1-point line
/// once content scrolls under it. Stick it with `safeAreaInset(edge: .top)`.
struct MbTopBar<Actions: View>: View {
    let title: String
    var subtitle: String?
    /// Set when the subtitle is a choice: the title and subtitle then open its menu, with a chevron saying so.
    var onSubtitle: (() -> Void)?
    var home = false
    var onBack: (() -> Void)?
    /// The back button's name; "back" when nil.
    var backLabel: String?
    var scrolled = false
    let actions: Actions

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @ScaledMetric(relativeTo: .body) private var minHeight: CGFloat = 56

    init(
        title: String, subtitle: String? = nil, onSubtitle: (() -> Void)? = nil, home: Bool = false, onBack: (() -> Void)? = nil,
        backLabel: String? = nil, scrolled: Bool = false, @ViewBuilder actions: () -> Actions
    ) {
        self.title = title
        self.subtitle = subtitle
        self.onSubtitle = onSubtitle
        self.home = home
        self.onBack = onBack
        self.backLabel = backLabel
        self.scrolled = scrolled
        self.actions = actions()
    }

    var body: some View {
        let colors = theme.colors
        VStack(spacing: 0) {
            HStack(spacing: Tokens.Space.s2) {
                if let onBack {
                    MbIconButton(icon: "arrow-left", label: backLabel ?? l10n.t("action-back"), action: onBack)
                } else {
                    Spacer().frame(width: Tokens.Space.s2)
                }
                Group {
                    if let onSubtitle {
                        Button(action: onSubtitle) { titles }.buttonStyle(.plain)
                    } else {
                        titles
                    }
                }
                // The title is never cut with "…": the page below gives way to the lines it needs.
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: Tokens.Space.s1) { actions }
            }
            .padding(.horizontal, Tokens.Space.s2)
            .padding(.vertical, Tokens.Space.s2)
            .frame(minHeight: minHeight)
            if scrolled { MbHairline() }
        }
        .frame(maxWidth: .infinity)
        .background(colors.bg)
    }

    private var titles: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(verbatim: title)
                .mbText(home ? theme.type.display : theme.type.title).foregroundStyle(theme.colors.fg)
                .accessibilityAddTraits(.isHeader)
            if let subtitle, !subtitle.isEmpty {
                HStack(spacing: Tokens.Space.s1) {
                    Text(verbatim: subtitle).mbText(theme.type.small)
                    if onSubtitle != nil { MbIconImage(name: "chevron-down", size: 14, color: theme.colors.mainText) }
                }
                .foregroundStyle(onSubtitle != nil ? theme.colors.mainText : theme.colors.fg2)
            }
        }
        .contentShape(Rectangle())
    }
}

extension MbTopBar where Actions == EmptyView {
    init(
        title: String, subtitle: String? = nil, home: Bool = false, onBack: (() -> Void)? = nil,
        backLabel: String? = nil, scrolled: Bool = false
    ) {
        self.init(title: title, subtitle: subtitle, home: home, onBack: onBack, backLabel: backLabel, scrolled: scrolled) {
            EmptyView()
        }
    }
}

#Preview("Navigation · RTL · Waha") {
    @Previewable @State var tab = "a"
    @Previewable @State var nav = "home"
    let items = [
        MbNavItem(id: "home", label: "الرئيسية", icon: "house"),
        MbNavItem(id: "inbox", label: "الرسائل", icon: "inbox", badgeCount: 3),
        MbNavItem(id: "more", label: "المزيد", icon: "menu"),
    ]
    return VStack(spacing: 0) {
        MbTopBar(title: "الحضور", subtitle: "الصف الأول أ", onBack: {}, scrolled: true) {
            MbIconButton(icon: "search", label: "بحث") {}
        }
        MbSchoolHeader(schoolName: "مدرسة السدر", roleAndPerson: "مدير المدرسة · عبد الرحمن بن سالم") {}
        MbTabs(tabs: [MbTabItem(id: "a", label: "أمين"), MbTabItem(id: "b", label: "سلمى", badgeCount: 2)], selectedId: tab) { tab = $0 }
        Spacer()
        MbBottomBar(items: items, selectedId: nav) { nav = $0 }
    }
    .mbTheme(paletteId: nil, styleId: "waha", appearance: .light)
    .environment(\.layoutDirection, .rightToLeft)
}

#Preview("Side navigation · RTL · Daftar dark") {
    MbNavigationRail(
        schoolName: "مدرسة السدر",
        sections: [
            MbNavSection(id: "a", title: nil, items: [
                MbNavItem(id: "home", label: "الرئيسية", icon: "house"), MbNavItem(id: "inbox", label: "الرسائل", icon: "inbox", badgeCount: 3),
            ]),
            MbNavSection(id: "b", title: "الإدارة", items: [MbNavItem(id: "tuition", label: "الرسوم", icon: "banknote")]),
        ],
        selectedId: "home", searchLabel: "بحث", footerItems: [], onSearch: {}, onSelect: { _ in }, onSwitchSchool: {}
    )
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(Color.black)
    .mbTheme(paletteId: nil, styleId: "daftar", appearance: .dark)
    .environment(\.layoutDirection, .rightToLeft)
}
